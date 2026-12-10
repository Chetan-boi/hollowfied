//! Developer tooling, all off unless an environment variable turns it on:
//!
//! - `HOLLOW_BOT=1`      a simple autoplayer drives the game (smoke-tests the whole loop);
//!                       `HOLLOW_BOT=2` is the same bot but it never dodges
//! - `HOLLOW_GOD=1`      the player takes no damage
//! - `HOLLOW_DEPTH=n`    runs start at depth n
//! - `HOLLOW_SHOTS=dir`  save a screenshot into `dir` every `HOLLOW_SHOT_EVERY` seconds (default 5)
//! - `HOLLOW_SPEED=x`    run the simulation x times faster (capped by the 50ms step limit)
//! - `HOLLOW_QUIT=secs`  exit after this many seconds

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use crate::combat::{EnemyShot, Portal};
use crate::enemy::{Act, Ai, Enemy};
use crate::game::{Clock, Intent, Phase, Run};
use crate::player::{Player, BODY};

#[derive(Resource, Default)]
pub struct DevFlags {
    pub bot: bool,
    /// The bot sidesteps telegraphed attacks and bullets.
    bot_dodges: bool,
    pub god: bool,
    pub speed: f32,
    shots: Option<String>,
    shot_every: f32,
    quit_after: Option<f32>,
}

impl DevFlags {
    pub fn from_env() -> Self {
        let on = |k: &str| std::env::var(k).map(|v| v != "0" && !v.is_empty()).unwrap_or(false);
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
        Self {
            bot: on("HOLLOW_BOT"),
            bot_dodges: std::env::var("HOLLOW_BOT").map(|v| v != "2").unwrap_or(true),
            god: on("HOLLOW_GOD"),
            speed: num("HOLLOW_SPEED").unwrap_or(1.0).clamp(0.1, 8.0),
            shots: std::env::var("HOLLOW_SHOTS").ok().filter(|s| !s.is_empty()),
            shot_every: num("HOLLOW_SHOT_EVERY").unwrap_or(5.0),
            quit_after: num("HOLLOW_QUIT"),
        }
    }
}

#[derive(Default)]
pub struct BotState {
    phase: Option<Phase>,
    phase_t: f32,
    strafe: f32,
    strafe_t: f32,
    healed: bool,
}

pub fn bot_system(
    flags: Res<DevFlags>,
    run: Res<Run>,
    clock: Res<Clock>,
    mut intent: ResMut<Intent>,
    mut st: Local<BotState>,
    players: Query<(&Transform, &Player)>,
    enemies: Query<(&Transform, &Enemy)>,
    shots: Query<(&Transform, &EnemyShot)>,
    portals: Query<&Transform, With<Portal>>,
) {
    if !flags.bot {
        return;
    }
    let mut i = Intent::default();
    if st.phase != Some(run.phase) {
        st.phase = Some(run.phase);
        st.phase_t = 0.0;
        st.healed = false;
    }
    st.phase_t += clock.raw_dt;
    st.strafe_t -= clock.raw_dt;
    if st.strafe_t <= 0.0 {
        st.strafe_t = 1.3;
        st.strafe = if st.strafe > 0.0 { -1.0 } else { 1.0 };
    }

    match run.phase {
        Phase::Title | Phase::Dead | Phase::Victory | Phase::Paused => i.confirm = st.phase_t > 1.5,
        Phase::Upgrade => {
            if st.phase_t > 0.5 && !st.healed {
                st.healed = true;
                i.heal = true;
            }
            if st.phase_t > 1.2 {
                i.choice = Some(0);
            }
        }
        Phase::Playing => {
            if let Some((ptf, p)) = players.iter().next() {
                let feet = ptf.translation.truncate();
                let body = feet + BODY;
                let target = enemies
                    .iter()
                    .filter(|(_, e)| e.alive())
                    .map(|(t, e)| (t.translation.truncate() + e.body() - body, e))
                    .min_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()));

                if let Some((d, en)) = target {
                    let dist = d.length();
                    let dir = d.normalize_or_zero();
                    let perp = Vec2::new(-dir.y, dir.x) * st.strafe;
                    let reach = 48.0 + en.radius;
                    i.mv = if dist > reach { (dir + perp * 0.35).normalize_or_zero() } else { perp };
                    i.slash = dist < reach + 14.0;
                    i.getsuga = dist > 70.0 && dist < 360.0 && (p.rei >= 60.0 || p.masked());
                    i.mask = p.gauge >= 100.0;
                    // Sidestep telegraphed lunges, thrusts and blasts.
                    if let Ai::Windup { t, act, .. } = en.ai {
                        let danger = matches!(act, Act::Lunge { .. } | Act::Line | Act::Explode);
                        if flags.bot_dodges && danger && t < 0.16 && dist < 260.0 {
                            i.mv = if matches!(act, Act::Explode) { -dir } else { perp };
                            i.dash = true;
                        }
                    }
                } else if let Some(portal) = portals.iter().next() {
                    i.mv = (portal.translation.truncate() - feet).normalize_or_zero();
                } else {
                    i.mv = (Vec2::new(0.0, -40.0) - feet).clamp_length_max(1.0);
                }

                // Dodge bullets that are about to connect.
                for (stf, shot) in shots.iter() {
                    let rel = body - stf.translation.truncate();
                    let closing = shot.vel.normalize_or_zero().dot(rel.normalize_or_zero());
                    if flags.bot_dodges && rel.length() < 60.0 && closing > 0.75 {
                        let side = Vec2::new(-shot.vel.y, shot.vel.x).normalize_or_zero() * st.strafe;
                        i.mv = side;
                        i.dash = true;
                        break;
                    }
                }
            }
        }
    }
    *intent = i;
}

pub fn dev_system(
    mut commands: Commands,
    flags: Res<DevFlags>,
    time: Res<Time>,
    run: Res<Run>,
    players: Query<&Player>,
    mut shot_t: Local<f32>,
    mut shot_n: Local<u32>,
    mut shot_phase: Local<(Option<Phase>, f32)>,
    mut log_t: Local<f32>,
    mut last_phase: Local<Option<Phase>>,
) {
    let dt = time.delta_secs();
    if let Some(dir) = &flags.shots {
        // One shot on a timer, plus one shortly after every phase change (catches the menus).
        *shot_t += dt;
        if shot_phase.0 != Some(run.phase) {
            *shot_phase = (Some(run.phase), 0.7);
        }
        let mut name = None;
        if shot_phase.1 > 0.0 {
            shot_phase.1 -= dt;
            if shot_phase.1 <= 0.0 {
                name = Some(format!("{:?}", run.phase).to_lowercase());
            }
        }
        if *shot_t >= flags.shot_every {
            *shot_t = 0.0;
            name = Some("play".into());
        }
        if let Some(name) = name {
            *shot_n += 1;
            let _ = std::fs::create_dir_all(dir);
            let path = format!("{dir}/{:03}_{name}_d{}.png", *shot_n, run.depth);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
    }
    if flags.bot {
        *log_t += dt;
        let changed = *last_phase != Some(run.phase);
        if changed || *log_t >= 5.0 {
            *log_t = 0.0;
            *last_phase = Some(run.phase);
            let hp = players.iter().next().map(|p| p.hp).unwrap_or(0.0);
            println!(
                "[bot] t={:.0}s phase={:?} depth={} hp={:.0} kills={} souls={} upgrades={}",
                time.elapsed_secs(),
                run.phase,
                run.depth,
                hp,
                run.kills,
                run.souls,
                run.taken.len()
            );
        }
    }
    if let Some(limit) = flags.quit_after {
        if time.elapsed_secs() >= limit {
            std::process::exit(0);
        }
    }
}
