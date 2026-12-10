//! The player: input, movement, slash combo, Getsuga, Shunpo and the Hollow mask.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::arena::Arena;
use crate::assets::GameAssets;
use crate::combat::{DamageQueue, EnemyShot, Hit, HitKind, PlayerShot};
use crate::config::cfg;
use crate::dev::DevFlags;
use crate::enemy::Enemy;
use crate::fx::{self, Fade, FloorEntity, MainCamera, ScreenShake, YSort};
use crate::game::{Clock, Intent, Phase, PlayerStats, Run};
use crate::rng::Rng;
use crate::sfx::{Sfx, Sound};
use crate::ui::CardClick;

/// Offset from a character's feet to the middle of their body, where hits are measured.
pub const BODY: Vec2 = Vec2::new(0.0, 24.0);
pub const PLAYER_RADIUS: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Facing {
    #[default]
    Down,
    Up,
    Left,
    Right,
}

pub fn facing_of(v: Vec2) -> Facing {
    if v.y.abs() > v.x.abs() {
        if v.y > 0.0 { Facing::Up } else { Facing::Down }
    } else if v.x > 0.0 {
        Facing::Right
    } else {
        Facing::Left
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Act {
    #[default]
    Idle,
    Walk,
    Slash,
    Dash,
}

#[derive(Component, Default)]
pub struct Player {
    pub hp: f32,
    pub rei: f32,
    /// Hollow gauge, 0..100. While the mask is on it drains instead of filling.
    pub gauge: f32,
    pub mask_t: f32,

    pub facing: Facing,
    pub aim: Vec2,
    pub act: Act,
    act_t: f32,
    slash_cd: f32,
    getsuga_cd: f32,
    dash_dir: Vec2,
    pub dash_ready: u32,
    pub dash_recharge: f32,
    dash_buf: f32,
    mask_buf: f32,
    dash_hit: Vec<Entity>,
    combo: u32,
    combo_t: f32,
    push: Vec2,
    trail_t: f32,
    aura_t: f32,

    pub iframes: f32,
    pub hurt_t: f32,
    walk_t: f32,
    walk_frame: bool,
    pub dead: bool,
}

impl Player {
    pub fn fresh(stats: &PlayerStats) -> Self {
        Self {
            hp: stats.max_hp,
            rei: stats.max_rei,
            aim: Vec2::NEG_Y,
            dash_ready: stats.dash_charges,
            ..default()
        }
    }

    pub fn on_new_floor(&mut self) {
        self.act = Act::Idle;
        self.push = Vec2::ZERO;
        self.iframes = self.iframes.max(1.0);
        self.facing = Facing::Up;
        self.aim = Vec2::Y;
    }

    pub fn masked(&self) -> bool {
        self.mask_t > 0.0
    }

    pub fn add_gauge(&mut self, amount: f32) {
        if !self.masked() {
            self.gauge = (self.gauge + amount).min(100.0);
        }
    }
}

#[derive(Component)]
pub struct NelCompanion;

pub fn spawn_player(commands: &mut Commands, assets: &GameAssets, stats: &PlayerStats) {
    commands
        .spawn((
            Player::fresh(stats),
            Sprite { image: assets.ichigo_normal_down.clone(), ..default() },
            Anchor::BOTTOM_CENTER,
            Transform::from_xyz(0.0, 0.0, 10.0),
            YSort,
        ))
        .with_children(|c| {
            c.spawn(fx::shadow_bundle(assets, 30.0));
        });

    commands
        .spawn((
            NelCompanion,
            Sprite { image: assets.nel_kid_down.clone(), ..default() },
            Anchor::BOTTOM_CENTER,
            Transform::from_xyz(-30.0, -10.0, 10.0),
            YSort,
        ))
        .with_children(|c| {
            c.spawn(fx::shadow_bundle(assets, 16.0));
        });
}

// ---------------------------------------------------------------------------
// Input → Intent
// ---------------------------------------------------------------------------

pub fn input_system(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    flags: Res<DevFlags>,
    run: Res<Run>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut click: ResMut<CardClick>,
    mut intent: ResMut<Intent>,
) {
    let clicked = click.0.take();
    if flags.bot {
        return;
    }
    let mut i = Intent::default();

    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        i.mv.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        i.mv.y -= 1.0;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        i.mv.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        i.mv.x += 1.0;
    }
    i.mv = i.mv.normalize_or_zero();

    if let (Some(w), Some((cam, cam_tf))) = (windows.iter().next(), cams.iter().next()) {
        if let Some(pos) = w.cursor_position() {
            i.cursor = cam.viewport_to_world_2d(cam_tf, pos).ok();
        }
    }

    let lmb = mouse.pressed(MouseButton::Left);
    let rmb = mouse.pressed(MouseButton::Right);
    i.slash = lmb || keys.pressed(KeyCode::KeyJ);
    i.getsuga = rmb || keys.pressed(KeyCode::KeyK);
    i.mouse_aim = lmb || rmb;
    i.dash = keys.just_pressed(KeyCode::Space)
        || keys.just_pressed(KeyCode::ShiftLeft)
        || keys.just_pressed(KeyCode::ShiftRight);
    i.mask = keys.just_pressed(KeyCode::KeyQ) || keys.just_pressed(KeyCode::KeyE) || keys.just_pressed(KeyCode::KeyF);
    i.pause = keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP);
    i.reroll = keys.just_pressed(KeyCode::KeyR);
    i.heal = keys.just_pressed(KeyCode::KeyH);
    i.restart = keys.just_pressed(KeyCode::KeyR);

    let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
    i.confirm = match run.phase {
        Phase::Playing | Phase::Upgrade => enter,
        Phase::Paused => enter || keys.just_pressed(KeyCode::Space),
        _ => enter || keys.just_pressed(KeyCode::Space) || mouse.just_pressed(MouseButton::Left),
    };

    for (n, (a, b)) in [
        (KeyCode::Digit1, KeyCode::Numpad1),
        (KeyCode::Digit2, KeyCode::Numpad2),
        (KeyCode::Digit3, KeyCode::Numpad3),
    ]
    .into_iter()
    .enumerate()
    {
        if keys.just_pressed(a) || keys.just_pressed(b) {
            i.choice = Some(n);
        }
    }
    if clicked.is_some() {
        i.choice = clicked;
    }

    *intent = i;
}

// ---------------------------------------------------------------------------
// Player update
// ---------------------------------------------------------------------------

/// Total outgoing damage for an attack with `base` damage, and whether it crit.
fn outgoing(stats: &PlayerStats, p: &Player, rng: &mut Rng, base: f32) -> (f32, bool) {
    let c = &cfg().player;
    let mut d = base;
    if stats.bankai {
        d *= c.bankai_damage_mult;
    }
    if p.masked() {
        d *= c.mask_damage_mult;
    }
    if p.hp < stats.max_hp * 0.4 {
        d *= 1.0 + stats.low_hp_bonus;
    }
    let crit = rng.chance(stats.crit);
    if crit {
        d *= 2.0;
    }
    (d, crit)
}

fn blade_color(stats: &PlayerStats, p: &Player) -> Color {
    if p.masked() {
        Color::srgb(1.0, 0.12, 0.18)
    } else if stats.bankai {
        Color::srgb(1.0, 0.38, 0.38)
    } else {
        Color::srgb(0.75, 0.9, 1.0)
    }
}

pub fn player_system(
    mut commands: Commands,
    mut clock: ResMut<Clock>,
    intent: Res<Intent>,
    stats: Res<PlayerStats>,
    arena: Res<Arena>,
    assets: Res<GameAssets>,
    mut rng: ResMut<Rng>,
    mut shake: ResMut<ScreenShake>,
    mut sfx: ResMut<Sfx>,
    mut hits: ResMut<DamageQueue>,
    mut players: Query<(&mut Transform, &mut Player, &Sprite)>,
    enemies: Query<(Entity, &Transform, &Enemy), Without<Player>>,
    shots: Query<(Entity, &Transform), (With<EnemyShot>, Without<Player>)>,
) {
    let Some((mut tf, mut p, sprite)) = players.iter_mut().next() else { return };
    let p = &mut *p;
    if p.dead {
        return;
    }
    let c = &cfg().player;
    let raw = clock.raw_dt;
    let dt = clock.dt;

    // Buffer one-shot inputs so presses during hit-stop or mid-swing still register.
    if intent.dash {
        p.dash_buf = 0.18;
    }
    if intent.mask {
        p.mask_buf = 0.3;
    }
    p.dash_buf -= raw;
    p.mask_buf -= raw;
    if dt <= 0.0 {
        return;
    }

    let mut pos = tf.translation.truncate();
    let body = pos + BODY;

    // Timers & resources
    p.slash_cd -= dt;
    p.getsuga_cd -= dt;
    p.combo_t -= dt;
    p.iframes -= dt;
    p.hurt_t -= dt;
    p.rei = (p.rei + stats.rei_regen * dt).min(stats.max_rei);
    if p.dash_ready < stats.dash_charges {
        p.dash_recharge += dt;
        if p.dash_recharge >= stats.dash_cooldown {
            p.dash_recharge = 0.0;
            p.dash_ready += 1;
        }
    } else {
        p.dash_recharge = 0.0;
    }

    let nearest = |range: f32| -> Option<Vec2> {
        enemies
            .iter()
            .filter(|(_, _, e)| e.alive())
            .map(|(_, et, e)| et.translation.truncate() + e.body() - body)
            .filter(|d| d.length() < range)
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .map(|d| d.normalize_or(Vec2::NEG_Y))
    };
    let aim_for = |range: f32, fallback: Vec2| -> Vec2 {
        if intent.mouse_aim {
            if let Some(cur) = intent.cursor {
                return (cur - body).normalize_or(fallback);
            }
        }
        nearest(range).unwrap_or(fallback)
    };

    // --- Hollow mask -----------------------------------------------------
    if p.mask_buf > 0.0 && p.gauge >= 100.0 && !p.masked() {
        p.mask_buf = 0.0;
        p.mask_t = stats.mask_duration;
        p.iframes = p.iframes.max(0.6);
        shake.add(0.55);
        sfx.play(Sound::Mask, 1.0);
        clock.stop(0.12);
        fx::ground_ring(&mut commands, &assets, pos, Color::srgba(1.0, 0.15, 0.2, 0.9), 150.0, 0.4);
        fx::burst(&mut commands, &mut rng, body, Color::srgb(1.0, 0.1, 0.15), 26, 320.0);
        fx::burst(&mut commands, &mut rng, body, Color::srgb(0.05, 0.02, 0.05), 18, 240.0);
        for (e, et, en) in enemies.iter() {
            if !en.alive() {
                continue;
            }
            let d = et.translation.truncate() + en.body() - body;
            if d.length() < 150.0 {
                hits.0.push(Hit { target: e, amount: 30.0, knock: d.normalize_or_zero() * 340.0, crit: false, kind: HitKind::Other });
            }
        }
        for (e, st) in shots.iter() {
            if st.translation.truncate().distance(body) < 190.0 {
                commands.entity(e).despawn();
            }
        }
    }
    if p.masked() {
        p.mask_t -= dt;
        p.gauge = (p.mask_t / stats.mask_duration * 100.0).clamp(0.0, 100.0);
        p.aura_t -= dt;
        if p.aura_t <= 0.0 {
            p.aura_t = 0.05;
            let col = if rng.chance(0.5) { Color::srgb(1.0, 0.1, 0.15) } else { Color::srgb(0.08, 0.02, 0.05) };
            let at = pos + Vec2::new(rng.range(-10.0, 10.0), rng.range(4.0, 40.0));
            fx::burst(&mut commands, &mut rng, at, col, 1, 50.0);
        }
        if p.mask_t <= 0.0 {
            p.gauge = 0.0;
            fx::flash_step(&mut commands, &assets, pos, Color::srgba(1.0, 0.3, 0.3, 0.8));
        }
    }

    // --- Shunpo ------------------------------------------------------------
    if p.dash_buf > 0.0 && p.dash_ready > 0 && p.act != Act::Dash {
        p.dash_buf = 0.0;
        p.dash_ready -= 1;
        p.dash_dir = if intent.mv != Vec2::ZERO { intent.mv } else { p.aim };
        p.act = Act::Dash;
        p.act_t = c.dash_duration;
        p.iframes = p.iframes.max(c.dash_duration + 0.1);
        p.dash_hit.clear();
        p.facing = facing_of(p.dash_dir);
        shake.add(0.05);
        sfx.play(Sound::Dash, 0.6);
        fx::flash_step(&mut commands, &assets, pos, Color::srgba(0.85, 0.9, 1.0, 0.75));
    }

    // --- Slash ---------------------------------------------------------------
    if intent.slash && p.slash_cd <= 0.0 && p.act != Act::Dash {
        let aim = aim_for(150.0, p.aim);
        p.aim = aim;
        p.facing = facing_of(aim);
        p.combo = if p.combo_t > 0.0 { p.combo % 3 + 1 } else { 1 };
        let finisher = p.combo == 3;
        p.combo_t = 0.8;
        p.slash_cd = (c.slash_cooldown + if finisher { 0.14 } else { 0.0 }) / stats.attack_speed;
        p.act = Act::Slash;
        p.act_t = 0.17;
        p.push = aim * if finisher { 170.0 } else { 110.0 };
        sfx.play(Sound::Slash, if finisher { 0.75 } else { 0.5 });

        let range = c.slash_range * stats.melee_range * if finisher { 1.25 } else { 1.0 };
        let half_arc = (c.slash_arc_deg * 0.5 + if finisher { 25.0 } else { 0.0 }).to_radians();
        let base = c.slash_damage * stats.melee_mult * if finisher { 1.7 } else { 1.0 };
        let mut landed = false;
        for (e, et, en) in enemies.iter() {
            if !en.alive() {
                continue;
            }
            let d = et.translation.truncate() + en.body() - body;
            let dist = d.length();
            if dist - en.radius < range && (dist < 24.0 || aim.angle_to(d).abs() < half_arc) {
                let (amount, crit) = outgoing(&stats, p, &mut rng, base);
                let knock = aim * if finisher { 300.0 } else { 150.0 };
                hits.0.push(Hit { target: e, amount, knock, crit, kind: HitKind::Melee });
                landed = true;
            }
        }
        if stats.deflect {
            for (e, st) in shots.iter() {
                let d = st.translation.truncate() - body;
                if d.length() < range + 10.0 && aim.angle_to(d).abs() < half_arc {
                    commands.entity(e).despawn();
                    fx::hit_spark(&mut commands, &assets, st.translation.truncate(), Color::srgb(0.8, 0.95, 1.0), 0.7);
                }
            }
        }
        if landed {
            shake.add(if finisher { 0.16 } else { 0.08 });
        }

        let scale = range / 40.0;
        let col = blade_color(&stats, p);
        commands.spawn((
            Sprite { image: assets.slash.clone(), color: col, flip_y: p.combo == 2, ..default() },
            Transform::from_xyz(body.x + aim.x * 12.0 * scale, body.y + aim.y * 12.0 * scale, 22.0)
                .with_rotation(Quat::from_rotation_z(aim.to_angle()))
                .with_scale(Vec3::splat(scale)),
            Fade::new(if finisher { 0.2 } else { 0.14 }, 1.0),
            FloorEntity,
        ));
    }

    // --- Getsuga -------------------------------------------------------------
    let free = p.masked();
    if intent.getsuga && p.getsuga_cd <= 0.0 && p.act != Act::Dash && (free || p.rei >= c.getsuga_cost) {
        let aim = aim_for(460.0, p.aim);
        p.aim = aim;
        p.facing = facing_of(aim);
        if !free {
            p.rei -= c.getsuga_cost;
        }
        p.getsuga_cd = c.getsuga_cooldown / stats.attack_speed;
        p.slash_cd = p.slash_cd.max(0.12);
        p.act = Act::Slash;
        p.act_t = 0.2;
        p.push = -aim * 70.0;
        shake.add(0.1);
        sfx.play(Sound::Getsuga, 0.8);

        let n = stats.getsuga_count;
        let col = blade_color(&stats, p);
        let image = if stats.bankai || free { assets.getsuga_bankai.clone() } else { assets.getsuga_shikai.clone() };
        for i in 0..n {
            let off = (i as f32 - (n as f32 - 1.0) * 0.5) * 0.2;
            let dir = Vec2::from_angle(aim.to_angle() + off);
            let (damage, crit) = outgoing(&stats, p, &mut rng, c.getsuga_damage * stats.getsuga_mult);
            let start = body + dir * 22.0;
            commands.spawn((
                PlayerShot {
                    vel: dir * c.getsuga_speed,
                    life: c.getsuga_lifetime,
                    damage,
                    crit,
                    pierce: stats.pierce,
                    radius: 20.0,
                    explosive: stats.explosive,
                    hit: Vec::new(),
                },
                Sprite { image: image.clone(), color: col, ..default() },
                Transform::from_xyz(start.x, start.y, 22.0)
                    .with_rotation(Quat::from_rotation_z(dir.to_angle() + std::f32::consts::FRAC_PI_2)),
                FloorEntity,
            ));
        }
    }

    // --- Movement ------------------------------------------------------------
    let mut speed = stats.speed;
    if stats.bankai {
        speed *= c.bankai_speed_mult;
    }
    if p.masked() {
        speed *= c.mask_speed_mult;
    }
    let vel = match p.act {
        Act::Dash => p.dash_dir * c.dash_speed,
        Act::Slash => intent.mv * speed * 0.45,
        _ => {
            if intent.mv != Vec2::ZERO {
                p.act = Act::Walk;
                p.aim = intent.mv;
                p.facing = facing_of(intent.mv);
                p.walk_t += dt;
                if p.walk_t > 0.18 {
                    p.walk_t = 0.0;
                    p.walk_frame = !p.walk_frame;
                }
            } else {
                p.act = Act::Idle;
            }
            intent.mv * speed
        }
    };
    pos += (vel + p.push) * dt;
    p.push *= (1.0 - 12.0 * dt).max(0.0);
    pos = arena.resolve(pos, PLAYER_RADIUS);
    tf.translation.x = pos.x;
    tf.translation.y = pos.y;

    if p.act == Act::Dash {
        p.trail_t -= dt;
        if p.trail_t <= 0.0 {
            p.trail_t = 0.028;
            commands.spawn((
                Sprite {
                    image: sprite.image.clone(),
                    flip_x: sprite.flip_x,
                    color: Color::srgba(0.6, 0.8, 1.0, 0.5),
                    ..default()
                },
                Anchor::BOTTOM_CENTER,
                Transform::from_xyz(pos.x, pos.y, fx::z_for(pos.y) - 0.02),
                Fade::new(0.2, 0.5),
                FloorEntity,
            ));
        }
        if stats.dash_damage > 0.0 {
            for (e, et, en) in enemies.iter() {
                if !en.alive() || p.dash_hit.contains(&e) {
                    continue;
                }
                let d = et.translation.truncate() + en.body() - (pos + BODY);
                if d.length() < en.radius + 22.0 {
                    p.dash_hit.push(e);
                    let (amount, crit) = outgoing(&stats, p, &mut rng, stats.dash_damage);
                    hits.0.push(Hit { target: e, amount, knock: p.dash_dir * 120.0, crit, kind: HitKind::Other });
                }
            }
        }
    }

    if matches!(p.act, Act::Slash | Act::Dash) {
        p.act_t -= dt;
        if p.act_t <= 0.0 {
            p.act = Act::Idle;
        }
    }
}

// ---------------------------------------------------------------------------
// Sprite selection
// ---------------------------------------------------------------------------

pub fn player_animation_system(
    assets: Res<GameAssets>,
    stats: Res<PlayerStats>,
    clock: Res<Clock>,
    mut q: Query<(&Player, &mut Sprite)>,
) {
    use Facing::*;
    let a = &*assets;
    for (p, mut sprite) in q.iter_mut() {
        let attacking = p.act == Act::Slash;
        let walking = matches!(p.act, Act::Walk | Act::Dash);
        let step = p.walk_frame;

        let (image, flip) = if p.masked() {
            match (p.facing, attacking, walking) {
                (Right, true, _) => (&a.ichigo_hollow_right_stance, false),
                (Left, true, _) => (&a.ichigo_hollow_right_stance, true),
                (Right, _, _) => (&a.ichigo_hollow_right, false),
                (Left, _, _) => (&a.ichigo_hollow_right, true),
                (Up, false, true) if step => (&a.ichigo_hollow_up_walk, false),
                (Up, _, _) => (&a.ichigo_hollow_up, false),
                (Down, false, true) if step => (&a.ichigo_hollow_down_walk, false),
                (Down, _, _) => (&a.ichigo_hollow_down, false),
            }
        } else if stats.bankai {
            match (p.facing, attacking, walking) {
                (Right, true, _) => (&a.ichigo_bankai_right_stance, false),
                (Left, true, _) => (&a.ichigo_bankai_right_stance, true),
                (Right, _, true) => (&a.ichigo_bankai_right_walk, false),
                (Left, _, true) => (&a.ichigo_bankai_right_walk, true),
                (Right, _, _) => (&a.ichigo_bankai_right_walk, false),
                (Left, _, _) => (&a.ichigo_bankai_left, false),
                (Up, false, true) if step => (&a.ichigo_bankai_up_walk, false),
                (Up, _, _) => (&a.ichigo_bankai_up, false),
                (Down, false, true) if step => (&a.ichigo_bankai_down_walk, false),
                (Down, _, _) => (&a.ichigo_bankai_down, false),
            }
        } else {
            match (p.facing, attacking, walking) {
                (Right, true, _) => (&a.ichigo_normal_right_attack, false),
                (Left, true, _) => (&a.ichigo_normal_right_attack, true),
                (Right, _, true) => (&a.ichigo_normal_right_dash, false),
                (Left, _, true) => (&a.ichigo_normal_left_walk, false),
                (Right, _, _) => (&a.ichigo_normal_left_stance, true),
                (Left, _, _) => (&a.ichigo_normal_left_stance, false),
                (Up, _, _) => (&a.ichigo_normal_up, false),
                (Down, _, _) => (&a.ichigo_normal_down, false),
            }
        };
        if sprite.image != *image {
            sprite.image = image.clone();
        }
        sprite.flip_x = flip;

        sprite.color = if p.dead {
            Color::srgba(0.45, 0.1, 0.1, 0.85)
        } else if p.hurt_t > 0.0 {
            // Blink while the post-hit invulnerability lasts.
            let on = (clock.t * 22.0).sin() > 0.0;
            if p.hurt_t > cfg().player.hit_iframes - 0.12 {
                Color::srgb(1.0, 0.35, 0.35)
            } else {
                Color::srgba(1.0, 1.0, 1.0, if on { 1.0 } else { 0.35 })
            }
        } else {
            Color::WHITE
        };
    }
}

pub fn nel_system(
    clock: Res<Clock>,
    players: Query<(&Transform, &Player), Without<NelCompanion>>,
    mut nel: Query<(&mut Transform, &mut Sprite), With<NelCompanion>>,
) {
    let Some((pt, p)) = players.iter().next() else { return };
    let Some((mut nt, mut sprite)) = nel.iter_mut().next() else { return };
    let player = pt.translation.truncate();
    let target = player - p.aim.normalize_or(Vec2::NEG_Y) * 34.0 + Vec2::new(0.0, -4.0);
    let cur = nt.translation.truncate();
    // Teleport if left far behind (new floor), otherwise trot after the player.
    let next = if cur.distance(target) > 260.0 {
        target
    } else {
        cur.lerp(target, (4.0 * clock.dt).clamp(0.0, 1.0))
    };
    nt.translation.x = next.x;
    nt.translation.y = next.y;
    sprite.flip_x = player.x < next.x;
}
