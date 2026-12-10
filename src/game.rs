//! Run state, the upgrade pool, per-frame clock and the phase flow (title → floors → death).

use bevy::prelude::*;

use crate::config::cfg;
use crate::dev::DevFlags;
use crate::player::Player;
use crate::rng::Rng;
use crate::sfx::{Sfx, Sound};

// ---------------------------------------------------------------------------
// Phases & run
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    #[default]
    Title,
    Playing,
    Paused,
    /// Between floors: pick one of three upgrades.
    Upgrade,
    Dead,
    Victory,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BossId {
    Tosen,
    Gin,
    Grimmjow,
    Ulquiorra,
    Aizen,
}

pub const BOSS_ORDER: [BossId; 5] =
    [BossId::Tosen, BossId::Gin, BossId::Grimmjow, BossId::Ulquiorra, BossId::Aizen];

#[derive(Default)]
pub struct Floor {
    pub waves_left: u32,
    /// Seconds until the next wave is forced in even if enemies remain.
    pub wave_timer: f32,
    pub boss: Option<BossId>,
    pub boss_spawned: bool,
    pub cleared: bool,
    /// Counts up once the floor is cleared (delays the portal a beat).
    pub clear_t: f32,
    pub portal_open: bool,
}

pub struct Banner {
    pub title: String,
    pub sub: String,
    pub t: f32,
    pub dur: f32,
    pub color: Color,
}

#[derive(Resource, Default)]
pub struct Run {
    pub phase: Phase,
    pub depth: u32,
    pub kills: u32,
    pub souls: u32,
    pub time: f32,
    pub best_depth: u32,
    pub endless: bool,
    pub floor: Floor,

    pub offers: Vec<Upgrade>,
    pub reroll_cost: u32,
    pub heal_cost: u32,
    pub taken: Vec<Upgrade>,

    /// Black overlay alpha, eased toward `fade_target`.
    pub fade: f32,
    pub fade_target: f32,
    /// Set when the player steps into the portal; resolved once the fade completes.
    pub leaving: bool,
    pub death_t: f32,
    pub build_request: bool,
    pub snap_camera: bool,
    pub banner: Option<Banner>,
    pub won: bool,
}

impl Run {
    pub fn show_banner(&mut self, title: impl Into<String>, sub: impl Into<String>, dur: f32, color: Color) {
        self.banner = Some(Banner { title: title.into(), sub: sub.into(), t: 0.0, dur, color });
    }

    pub fn boss_for_depth(depth: u32) -> Option<BossId> {
        let every = cfg().game.boss_every.max(1);
        if depth == 0 || depth % every != 0 {
            return None;
        }
        Some(BOSS_ORDER[((depth / every - 1) as usize) % BOSS_ORDER.len()])
    }
}

pub fn playing(run: Res<Run>) -> bool {
    run.phase == Phase::Playing
}

// ---------------------------------------------------------------------------
// Clock (gameplay delta time: zero while paused, in menus or during hit-stop)
// ---------------------------------------------------------------------------

#[derive(Resource, Default)]
pub struct Clock {
    pub dt: f32,
    pub raw_dt: f32,
    pub hitstop: f32,
    pub t: f32,
}

impl Clock {
    pub fn stop(&mut self, secs: f32) {
        if cfg().feel.hitstop {
            self.hitstop = self.hitstop.max(secs);
        }
    }
}

pub fn clock_system(time: Res<Time>, flags: Res<DevFlags>, mut clock: ResMut<Clock>, run: Res<Run>) {
    let raw = (time.delta_secs() * flags.speed).min(0.05);
    clock.raw_dt = raw;
    if run.phase != Phase::Playing {
        clock.dt = 0.0;
    } else if clock.hitstop > 0.0 {
        clock.hitstop -= raw;
        clock.dt = 0.0;
    } else {
        clock.dt = raw;
    }
    clock.t += clock.dt;
}

// ---------------------------------------------------------------------------
// Intent (what the player — or the dev bot — wants to do this frame)
// ---------------------------------------------------------------------------

#[derive(Resource, Default)]
pub struct Intent {
    pub mv: Vec2,
    /// Mouse position in world space, if the cursor is inside the window.
    pub cursor: Option<Vec2>,
    pub slash: bool,
    pub getsuga: bool,
    /// True when the attack came from a mouse button (aim at the cursor instead of auto-aiming).
    pub mouse_aim: bool,
    pub dash: bool,
    pub mask: bool,
    pub confirm: bool,
    pub pause: bool,
    pub reroll: bool,
    /// Buy a heal on the upgrade screen.
    pub heal: bool,
    pub restart: bool,
    pub choice: Option<usize>,
}

// ---------------------------------------------------------------------------
// Player stats (base values + everything upgrades have changed this run)
// ---------------------------------------------------------------------------

#[derive(Resource, Clone)]
pub struct PlayerStats {
    pub max_hp: f32,
    pub max_rei: f32,
    pub rei_regen: f32,
    pub rei_per_hit: f32,
    pub speed: f32,
    pub melee_mult: f32,
    pub getsuga_mult: f32,
    pub attack_speed: f32,
    pub melee_range: f32,
    pub crit: f32,
    /// Multiplier on damage taken.
    pub armor: f32,
    pub getsuga_count: u32,
    pub pierce: u32,
    pub explosive: bool,
    pub heal_on_kill: f32,
    pub dash_cooldown: f32,
    pub dash_charges: u32,
    pub dash_damage: f32,
    pub soul_mult: f32,
    pub mask_duration: f32,
    pub mask_gain: f32,
    pub revives: u32,
    pub low_hp_bonus: f32,
    pub deflect: bool,
    pub bankai: bool,
}

impl Default for PlayerStats {
    fn default() -> Self {
        let p = &cfg().player;
        Self {
            max_hp: p.max_hp,
            max_rei: p.max_rei,
            rei_regen: p.rei_regen,
            rei_per_hit: p.rei_per_hit,
            speed: p.speed,
            melee_mult: 1.0,
            getsuga_mult: 1.0,
            attack_speed: 1.0,
            melee_range: 1.0,
            crit: 0.05,
            armor: 1.0,
            getsuga_count: 1,
            pierce: 0,
            explosive: false,
            heal_on_kill: 0.0,
            dash_cooldown: p.dash_cooldown,
            dash_charges: 1,
            dash_damage: 0.0,
            soul_mult: 1.0,
            mask_duration: p.mask_duration,
            mask_gain: 1.0,
            revives: 0,
            low_hp_bonus: 0.0,
            deflect: false,
            bankai: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Upgrades
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rarity {
    Common,
    Rare,
    Legendary,
}

impl Rarity {
    pub fn color(self) -> Color {
        match self {
            Rarity::Common => Color::srgb(0.78, 0.84, 0.92),
            Rarity::Rare => Color::srgb(0.35, 0.72, 1.0),
            Rarity::Legendary => Color::srgb(1.0, 0.62, 0.18),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Rarity::Common => "COMMON",
            Rarity::Rare => "RARE",
            Rarity::Legendary => "LEGENDARY",
        }
    }

    fn weight(self) -> f32 {
        match self {
            Rarity::Common => 6.0,
            Rarity::Rare => 3.0,
            Rarity::Legendary => 1.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Upgrade {
    SharpEdge,
    DenseReiatsu,
    Vitality,
    DeepReserves,
    Flow,
    Swift,
    QuickHands,
    WideArc,
    KeenEye,
    Hierro,
    Greed,
    Mend,
    FlashMaster,
    TwinFang,
    PiercingMoon,
    SoulEater,
    Afterimage,
    HollowRage,
    BloodMoon,
    DoubleStep,
    Deflect,
    BlackMoon,
    SecondWind,
}

pub struct UpgradeInfo {
    pub name: &'static str,
    pub desc: &'static str,
    pub rarity: Rarity,
    pub max: u32,
}

const ALL_UPGRADES: [Upgrade; 23] = [
    Upgrade::SharpEdge,
    Upgrade::DenseReiatsu,
    Upgrade::Vitality,
    Upgrade::DeepReserves,
    Upgrade::Flow,
    Upgrade::Swift,
    Upgrade::QuickHands,
    Upgrade::WideArc,
    Upgrade::KeenEye,
    Upgrade::Hierro,
    Upgrade::Greed,
    Upgrade::Mend,
    Upgrade::FlashMaster,
    Upgrade::TwinFang,
    Upgrade::PiercingMoon,
    Upgrade::SoulEater,
    Upgrade::Afterimage,
    Upgrade::HollowRage,
    Upgrade::BloodMoon,
    Upgrade::DoubleStep,
    Upgrade::Deflect,
    Upgrade::BlackMoon,
    Upgrade::SecondWind,
];

impl Upgrade {
    pub fn info(self) -> UpgradeInfo {
        use Rarity::*;
        let (name, desc, rarity, max) = match self {
            Upgrade::SharpEdge => ("Sharpened Edge", "+20% slash damage", Common, 9),
            Upgrade::DenseReiatsu => ("Dense Reiatsu", "+25% Getsuga damage", Common, 9),
            Upgrade::Vitality => ("Vitality", "+25 max HP and heal 25", Common, 9),
            Upgrade::DeepReserves => ("Deep Reserves", "+30 max Reiatsu", Common, 6),
            Upgrade::Flow => ("Flow", "+3 Reiatsu per slash hit, +50% regen", Common, 6),
            Upgrade::Swift => ("Swift Step", "+10% move speed", Common, 5),
            Upgrade::QuickHands => ("Quick Hands", "+15% attack speed", Common, 6),
            Upgrade::WideArc => ("Wide Arc", "+20% slash reach", Common, 4),
            Upgrade::KeenEye => ("Keen Eye", "+10% critical chance (crits deal double)", Common, 6),
            Upgrade::Hierro => ("Hierro", "Take 12% less damage", Common, 5),
            Upgrade::Greed => ("Reaper's Greed", "+50% souls from kills", Common, 3),
            Upgrade::Mend => ("Mend", "Heal 45% of max HP right now", Common, 99),
            Upgrade::FlashMaster => ("Flash Master", "Shunpo recharges 25% faster", Rare, 4),
            Upgrade::TwinFang => ("Twin Fang", "Getsuga fires one more crescent", Rare, 3),
            Upgrade::PiercingMoon => ("Piercing Moon", "Getsuga pierces one more enemy", Rare, 4),
            Upgrade::SoulEater => ("Soul Eater", "Heal 2 HP on every kill", Rare, 4),
            Upgrade::Afterimage => ("Afterimage", "Shunpo cuts enemies you pass through", Rare, 4),
            Upgrade::HollowRage => ("Hollow Rage", "Mask fills 35% faster and lasts 2s longer", Rare, 3),
            Upgrade::BloodMoon => ("Blood Moon", "+35% damage while below 40% HP", Rare, 3),
            Upgrade::DoubleStep => ("Double Step", "+1 Shunpo charge", Legendary, 2),
            Upgrade::Deflect => ("Deflect", "Slashes destroy enemy projectiles", Legendary, 1),
            Upgrade::BlackMoon => ("Black Moon", "Getsuga explodes on impact", Legendary, 1),
            Upgrade::SecondWind => ("Second Wind", "Cheat death once, returning at 40% HP", Legendary, 2),
        };
        UpgradeInfo { name, desc, rarity, max }
    }

    pub fn apply(self, s: &mut PlayerStats, p: &mut Player) {
        match self {
            Upgrade::SharpEdge => s.melee_mult += 0.20,
            Upgrade::DenseReiatsu => s.getsuga_mult += 0.25,
            Upgrade::Vitality => {
                s.max_hp += 25.0;
                p.hp = (p.hp + 25.0).min(s.max_hp);
            }
            Upgrade::DeepReserves => {
                s.max_rei += 30.0;
                p.rei = s.max_rei;
            }
            Upgrade::Flow => {
                s.rei_per_hit += 3.0;
                s.rei_regen += cfg().player.rei_regen * 0.5;
            }
            Upgrade::Swift => s.speed += cfg().player.speed * 0.10,
            Upgrade::QuickHands => s.attack_speed += 0.15,
            Upgrade::WideArc => s.melee_range += 0.20,
            Upgrade::KeenEye => s.crit += 0.10,
            Upgrade::Hierro => s.armor *= 0.88,
            Upgrade::Greed => s.soul_mult += 0.5,
            Upgrade::Mend => p.hp = (p.hp + s.max_hp * 0.45).min(s.max_hp),
            Upgrade::FlashMaster => s.dash_cooldown *= 0.75,
            Upgrade::TwinFang => s.getsuga_count += 1,
            Upgrade::PiercingMoon => s.pierce += 1,
            Upgrade::SoulEater => s.heal_on_kill += 2.0,
            Upgrade::Afterimage => s.dash_damage += 22.0,
            Upgrade::HollowRage => {
                s.mask_gain += 0.35;
                s.mask_duration += 2.0;
            }
            Upgrade::BloodMoon => s.low_hp_bonus += 0.35,
            Upgrade::DoubleStep => s.dash_charges += 1,
            Upgrade::Deflect => s.deflect = true,
            Upgrade::BlackMoon => s.explosive = true,
            Upgrade::SecondWind => s.revives += 1,
        }
    }
}

pub fn stacks(taken: &[Upgrade], u: Upgrade) -> u32 {
    taken.iter().filter(|&&t| t == u).count() as u32
}

/// Three distinct upgrades, weighted by rarity, skipping anything already maxed.
pub fn roll_offers(rng: &mut Rng, taken: &[Upgrade], hurt: bool) -> Vec<Upgrade> {
    let mut pool: Vec<Upgrade> = ALL_UPGRADES
        .iter()
        .copied()
        .filter(|&u| stacks(taken, u) < u.info().max)
        .filter(|&u| u != Upgrade::Mend || hurt)
        .collect();
    let mut out = Vec::new();
    while out.len() < 3 && !pool.is_empty() {
        let total: f32 = pool.iter().map(|u| u.info().rarity.weight()).sum();
        let mut roll = rng.range(0.0, total);
        let mut idx = pool.len() - 1;
        for (i, u) in pool.iter().enumerate() {
            roll -= u.info().rarity.weight();
            if roll <= 0.0 {
                idx = i;
                break;
            }
        }
        out.push(pool.remove(idx));
    }
    out
}

// ---------------------------------------------------------------------------
// Best-run record
// ---------------------------------------------------------------------------

const BEST_PATH: &str = "user_data/best.txt";

pub fn load_best() -> u32 {
    std::fs::read_to_string(BEST_PATH).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

fn save_best(depth: u32) {
    let _ = std::fs::create_dir_all("user_data");
    let _ = std::fs::write(BEST_PATH, depth.to_string());
}

// ---------------------------------------------------------------------------
// Phase flow
// ---------------------------------------------------------------------------

fn start_run(run: &mut Run, stats: &mut PlayerStats, player: &mut Player) {
    let best = run.best_depth;
    *run = Run { phase: Phase::Playing, depth: start_depth(), best_depth: best, ..default() };
    run.reroll_cost = 20;
    run.heal_cost = 60;
    run.fade = 1.0;
    run.fade_target = 0.0;
    run.build_request = true;
    *stats = PlayerStats::default();
    *player = Player::fresh(stats);
}

fn start_depth() -> u32 {
    std::env::var("HOLLOW_DEPTH").ok().and_then(|s| s.parse().ok()).unwrap_or(1).max(1)
}

fn record_best(run: &mut Run) {
    if run.depth > run.best_depth {
        run.best_depth = run.depth;
        save_best(run.depth);
    }
}

pub fn flow_system(
    clock: Res<Clock>,
    intent: Res<Intent>,
    mut run: ResMut<Run>,
    mut stats: ResMut<PlayerStats>,
    mut rng: ResMut<Rng>,
    mut sfx: ResMut<Sfx>,
    mut players: Query<&mut Player>,
) {
    let Some(mut player) = players.iter_mut().next() else { return };
    let dt = clock.raw_dt;

    // Fade overlay
    let step = dt * 2.6;
    run.fade = if run.fade < run.fade_target {
        (run.fade + step).min(run.fade_target)
    } else {
        (run.fade - step).max(run.fade_target)
    };

    if let Some(b) = run.banner.as_mut() {
        b.t += dt;
        if b.t >= b.dur {
            run.banner = None;
        }
    }

    match run.phase {
        Phase::Title => {
            if intent.confirm {
                sfx.play(Sound::Pick, 0.8);
                start_run(&mut run, &mut stats, &mut player);
            }
        }
        Phase::Playing => {
            run.time += clock.dt;
            if player.dead {
                run.death_t += dt;
                if run.death_t > 1.6 {
                    record_best(&mut run);
                    run.phase = Phase::Dead;
                }
            } else if run.leaving {
                if run.fade >= 0.999 {
                    run.leaving = false;
                    let final_depth = cfg().game.final_depth;
                    if run.depth == final_depth && !run.endless {
                        run.won = true;
                        record_best(&mut run);
                        run.phase = Phase::Victory;
                    } else {
                        let hurt = player.hp < stats.max_hp * 0.7;
                        run.offers = roll_offers(&mut rng, &run.taken, hurt);
                        run.phase = Phase::Upgrade;
                    }
                }
            } else if intent.pause {
                run.phase = Phase::Paused;
            }
        }
        Phase::Paused => {
            if intent.pause || intent.confirm {
                run.phase = Phase::Playing;
            } else if intent.restart {
                start_run(&mut run, &mut stats, &mut player);
            }
        }
        Phase::Upgrade => {
            if intent.reroll && run.souls < run.reroll_cost {
                sfx.play(Sound::Deny, 0.6);
            }
            if intent.reroll && run.souls >= run.reroll_cost {
                sfx.play(Sound::Soul, 0.7);
                run.souls -= run.reroll_cost;
                run.reroll_cost += 15;
                let hurt = player.hp < stats.max_hp * 0.7;
                run.offers = roll_offers(&mut rng, &run.taken, hurt);
            }
            if intent.heal {
                if run.souls >= run.heal_cost && player.hp < stats.max_hp {
                    sfx.play(Sound::Heal, 0.8);
                    run.souls -= run.heal_cost;
                    run.heal_cost += 40;
                    player.hp = (player.hp + stats.max_hp * 0.35).min(stats.max_hp);
                } else {
                    sfx.play(Sound::Deny, 0.6);
                }
            }
            if let Some(i) = intent.choice {
                if let Some(&u) = run.offers.get(i) {
                    u.apply(&mut stats, &mut player);
                    sfx.play(Sound::Pick, 0.8);
                    run.taken.push(u);
                    run.offers.clear();
                    run.depth += 1;
                    run.build_request = true;
                    run.fade_target = 0.0;
                    run.phase = Phase::Playing;
                }
            }
        }
        Phase::Dead => {
            if intent.confirm || intent.restart {
                start_run(&mut run, &mut stats, &mut player);
            }
        }
        Phase::Victory => {
            if intent.confirm {
                run.endless = true;
                let hurt = player.hp < stats.max_hp * 0.7;
                run.offers = roll_offers(&mut rng, &run.taken, hurt);
                run.phase = Phase::Upgrade;
            } else if intent.restart {
                start_run(&mut run, &mut stats, &mut player);
            }
        }
    }
}
