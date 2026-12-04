//! Tunables, loaded once from `config.toml` (falls back to built-in defaults).

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct GameSection {
    /// Camera zoom. 1.0 = one sprite pixel per screen pixel.
    pub zoom: f32,
    /// A boss guards every Nth depth.
    pub boss_every: u32,
    /// Beating the boss on this depth wins the run (endless mode continues after).
    pub final_depth: u32,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct PlayerSection {
    pub max_hp: f32,
    pub max_rei: f32,
    pub rei_regen: f32,
    pub rei_per_hit: f32,
    pub speed: f32,

    pub slash_damage: f32,
    pub slash_cooldown: f32,
    pub slash_range: f32,
    pub slash_arc_deg: f32,

    pub getsuga_damage: f32,
    pub getsuga_cost: f32,
    pub getsuga_cooldown: f32,
    pub getsuga_speed: f32,
    pub getsuga_lifetime: f32,

    pub dash_speed: f32,
    pub dash_duration: f32,
    pub dash_cooldown: f32,
    pub hit_iframes: f32,

    pub bankai_damage_mult: f32,
    pub bankai_speed_mult: f32,

    pub mask_duration: f32,
    pub mask_damage_mult: f32,
    pub mask_speed_mult: f32,
    /// Gauge gained per slash hit (gauge is 0..100). Getsuga hits give 1.5x, kills 2.5x.
    pub mask_gain_per_hit: f32,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct ScalingSection {
    /// Regular enemies gain this fraction of HP per depth.
    pub hp_per_depth: f32,
    /// All enemies gain this fraction of damage per depth.
    pub damage_per_depth: f32,
    /// Bosses gain this fraction of HP per depth past `final_depth` (endless).
    pub endless_boss_hp_per_depth: f32,
    pub wave_budget_base: f32,
    pub wave_budget_per_depth: f32,
}

#[derive(Deserialize, Debug, Clone, Copy, Default)]
#[serde(default)]
pub struct Unit {
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
}

const fn unit(hp: f32, speed: f32, damage: f32) -> Unit {
    Unit { hp, speed, damage }
}

#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct EnemySection {
    pub hound: Unit,
    pub alpha: Unit,
    pub bomber: Unit,
    pub menos: Unit,
    pub elite_menos: Unit,
    pub tosen: Unit,
    pub gin: Unit,
    pub grimmjow: Unit,
    pub ulquiorra: Unit,
    pub aizen: Unit,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(default)]
pub struct FeelSection {
    pub shake_max_offset_px: f32,
    pub shake_max_rot_rad: f32,
    pub shake_decay_rate: f32,
    pub hitstop: bool,
    /// Master sound volume, 0 mutes.
    pub volume: f32,
}

#[derive(Deserialize, Debug, Clone, Default)]
#[serde(default)]
pub struct GameConfig {
    pub game: GameSection,
    pub player: PlayerSection,
    pub scaling: ScalingSection,
    pub enemy: EnemySection,
    pub feel: FeelSection,
}

impl Default for GameSection {
    fn default() -> Self {
        Self { zoom: 1.5, boss_every: 3, final_depth: 15 }
    }
}

impl Default for PlayerSection {
    fn default() -> Self {
        Self {
            max_hp: 100.0,
            max_rei: 100.0,
            rei_regen: 4.0,
            rei_per_hit: 5.0,
            speed: 150.0,
            slash_damage: 14.0,
            slash_cooldown: 0.30,
            slash_range: 60.0,
            slash_arc_deg: 130.0,
            getsuga_damage: 30.0,
            getsuga_cost: 30.0,
            getsuga_cooldown: 0.35,
            getsuga_speed: 520.0,
            getsuga_lifetime: 0.7,
            dash_speed: 620.0,
            dash_duration: 0.16,
            dash_cooldown: 0.75,
            hit_iframes: 0.7,
            bankai_damage_mult: 1.3,
            bankai_speed_mult: 1.15,
            mask_duration: 8.0,
            mask_damage_mult: 1.6,
            mask_speed_mult: 1.2,
            mask_gain_per_hit: 1.0,
        }
    }
}

impl Default for ScalingSection {
    fn default() -> Self {
        Self {
            hp_per_depth: 0.15,
            damage_per_depth: 0.05,
            endless_boss_hp_per_depth: 0.12,
            wave_budget_base: 4.0,
            wave_budget_per_depth: 1.3,
        }
    }
}

impl Default for EnemySection {
    fn default() -> Self {
        Self {
            hound: unit(38.0, 105.0, 10.0),
            alpha: unit(110.0, 115.0, 14.0),
            bomber: unit(22.0, 150.0, 18.0),
            menos: unit(120.0, 40.0, 14.0),
            elite_menos: unit(220.0, 45.0, 14.0),
            tosen: unit(1400.0, 95.0, 14.0),
            gin: unit(2400.0, 110.0, 16.0),
            grimmjow: unit(3800.0, 130.0, 18.0),
            ulquiorra: unit(5500.0, 70.0, 20.0),
            aizen: unit(8000.0, 55.0, 22.0),
        }
    }
}

impl Default for FeelSection {
    fn default() -> Self {
        Self { shake_max_offset_px: 9.0, shake_max_rot_rad: 0.02, shake_decay_rate: 1.6, hitstop: true, volume: 0.6 }
    }
}

static GAME_CONFIG: std::sync::OnceLock<GameConfig> = std::sync::OnceLock::new();

pub fn cfg() -> &'static GameConfig {
    GAME_CONFIG.get_or_init(GameConfig::load)
}

impl GameConfig {
    fn load() -> Self {
        let path = "config.toml";
        match std::fs::read_to_string(path) {
            Ok(text) => match toml::from_str::<GameConfig>(&text) {
                Ok(cfg) => {
                    println!("[config] Loaded {path}");
                    cfg
                }
                Err(e) => {
                    eprintln!("[config] Parse error in {path}: {e}\n  -> Using built-in defaults.");
                    GameConfig::default()
                }
            },
            Err(e) => {
                eprintln!("[config] Could not read {path}: {e}\n  -> Using built-in defaults.");
                GameConfig::default()
            }
        }
    }
}
