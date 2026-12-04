//! Hollows and bosses: spawning, waves, AI and sprite selection.
//!
//! Every attack is a telegraphed `Windup` followed by an `Act`. Attacks can chain (repeat with a
//! shorter windup) or queue a follow-up act, which is how the bosses build their patterns.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::arena::Arena;
use crate::assets::GameAssets;
use crate::combat::{EnemyShot, PlayerHit, PlayerHits, Portal};
use crate::config::{cfg, Unit};
use crate::fx::{self, FloorEntity, ScreenShake, YSort};
use crate::game::{BossId, Clock, PlayerStats, Run};
use crate::player::{facing_of, Facing, Player, BODY, PLAYER_RADIUS};
use crate::rng::Rng;
use crate::sfx::{Sfx, Sound};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EnemyKind {
    /// Fast melee hollow that lunges.
    Hound,
    /// Bigger hound that lunges twice.
    Alpha,
    /// Small hound that runs at you and detonates.
    Bomber,
    /// Slow giant that fires a Cero.
    Menos,
    /// Menos that fires spreads and rings.
    EliteMenos,
    Boss(BossId),
}

impl EnemyKind {
    pub fn blood_color(self) -> Color {
        match self {
            EnemyKind::Hound | EnemyKind::Alpha => Color::srgb(0.75, 0.7, 0.62),
            EnemyKind::Bomber => Color::srgb(0.5, 1.0, 0.4),
            EnemyKind::Menos | EnemyKind::EliteMenos => Color::srgb(0.12, 0.1, 0.14),
            EnemyKind::Boss(_) => Color::srgb(0.95, 0.95, 1.0),
        }
    }

    fn unit(self) -> Unit {
        let e = &cfg().enemy;
        match self {
            EnemyKind::Hound => e.hound,
            EnemyKind::Alpha => e.alpha,
            EnemyKind::Bomber => e.bomber,
            EnemyKind::Menos => e.menos,
            EnemyKind::EliteMenos => e.elite_menos,
            EnemyKind::Boss(BossId::Tosen) => e.tosen,
            EnemyKind::Boss(BossId::Gin) => e.gin,
            EnemyKind::Boss(BossId::Grimmjow) => e.grimmjow,
            EnemyKind::Boss(BossId::Ulquiorra) => e.ulquiorra,
            EnemyKind::Boss(BossId::Aizen) => e.aizen,
        }
    }

    /// (hit radius, feet-to-body-centre height, sprite height, shadow width, sprite scale)
    fn shape(self) -> (f32, f32, f32, f32, f32) {
        match self {
            EnemyKind::Hound => (16.0, 16.0, 43.0, 44.0, 1.0),
            EnemyKind::Alpha => (21.0, 20.0, 43.0, 44.0, 1.3),
            EnemyKind::Bomber => (12.0, 11.0, 43.0, 44.0, 0.7),
            EnemyKind::Menos | EnemyKind::EliteMenos => (28.0, 50.0, 128.0, 64.0, 1.0),
            EnemyKind::Boss(BossId::Aizen) => (15.0, 30.0, 72.0, 28.0, 1.0),
            EnemyKind::Boss(_) => (15.0, 28.0, 64.0, 30.0, 1.0),
        }
    }

    pub fn boss_name(self) -> &'static str {
        match self {
            EnemyKind::Boss(BossId::Tosen) => "KANAME TOSEN",
            EnemyKind::Boss(BossId::Gin) => "GIN ICHIMARU",
            EnemyKind::Boss(BossId::Grimmjow) => "GRIMMJOW JAEGERJAQUEZ",
            EnemyKind::Boss(BossId::Ulquiorra) => "ULQUIORRA CIFER",
            EnemyKind::Boss(BossId::Aizen) => "SOSUKE AIZEN",
            _ => "",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Lunge { speed: f32, dur: f32 },
    Explode,
    Shot,
    Spread { n: u32, arc: f32 },
    Ring { n: u32 },
    /// A near-instant piercing thrust along a locked line.
    Line,
    Teleport,
    Summon,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ai {
    Chase,
    Windup { t: f32, total: f32, act: Act },
    Dash { t: f32, speed: f32 },
    Recover { t: f32 },
}

#[derive(Component)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub hp: f32,
    pub max_hp: f32,
    pub damage: f32,
    pub speed: f32,
    pub radius: f32,
    body_h: f32,
    pub ai: Ai,
    /// Direction locked in when a windup starts (lunges and thrusts commit to it).
    dir: Vec2,
    pub facing: Facing,
    /// Mirror the sprite (player is to the left).
    flip: bool,
    cd: [f32; 3],
    chain: u32,
    follow: Option<Act>,
    step: u32,
    strafe: f32,
    hit_player: bool,
    pub knock: Vec2,
    pub flash: f32,
    pub dying: Option<f32>,
    pub phase2: bool,
    walk_t: f32,
    walk_frame: bool,
    seed: f32,
}

impl Enemy {
    pub fn alive(&self) -> bool {
        self.dying.is_none()
    }

    pub fn body(&self) -> Vec2 {
        Vec2::new(0.0, self.body_h)
    }

    pub fn is_boss(&self) -> bool {
        matches!(self.kind, EnemyKind::Boss(_))
    }

    pub fn knock_resist(&self) -> f32 {
        match self.kind {
            EnemyKind::Boss(_) => 0.12,
            EnemyKind::Menos | EnemyKind::EliteMenos => 0.25,
            EnemyKind::Alpha => 0.6,
            _ => 1.0,
        }
    }
}

#[derive(Component)]
pub struct HpBar {
    owner: Entity,
    fill: bool,
}

const BAR_W: f32 = 26.0;

pub fn spawn_enemy(commands: &mut Commands, assets: &GameAssets, rng: &mut Rng, kind: EnemyKind, pos: Vec2, depth: u32) {
    let unit = kind.unit();
    let s = &cfg().scaling;
    let hp = match kind {
        EnemyKind::Boss(_) => {
            unit.hp * (1.0 + s.endless_boss_hp_per_depth * depth.saturating_sub(cfg().game.final_depth) as f32)
        }
        _ => unit.hp * (1.0 + s.hp_per_depth * depth.saturating_sub(1) as f32),
    };
    let (radius, body_h, sprite_h, shadow_w, scale) = kind.shape();
    let boss = matches!(kind, EnemyKind::Boss(_));
    let image = match kind {
        EnemyKind::Hound | EnemyKind::Alpha | EnemyKind::Bomber => assets.hound_right.clone(),
        EnemyKind::Menos | EnemyKind::EliteMenos => assets.menos_down.clone(),
        EnemyKind::Boss(BossId::Tosen) => assets.tosen_down.clone(),
        EnemyKind::Boss(BossId::Gin) => assets.gin_down.clone(),
        EnemyKind::Boss(BossId::Grimmjow) => assets.grimmjow_down.clone(),
        EnemyKind::Boss(BossId::Ulquiorra) => assets.ulquiorra_down.clone(),
        EnemyKind::Boss(BossId::Aizen) => assets.aizen_down.clone(),
    };

    let enemy = Enemy {
        kind,
        hp,
        max_hp: hp,
        damage: unit.damage,
        speed: unit.speed * rng.range(0.92, 1.08),
        radius,
        body_h: body_h * scale.max(1.0),
        ai: Ai::Recover { t: if boss { 1.0 } else { 0.25 } },
        dir: Vec2::NEG_Y,
        facing: Facing::Down,
        flip: false,
        cd: if boss { [1.0, 2.6, 6.0] } else { [rng.range(0.4, 1.6), 0.0, 0.0] },
        chain: 0,
        follow: None,
        step: 0,
        strafe: if rng.chance(0.5) { 1.0 } else { -1.0 },
        hit_player: false,
        knock: Vec2::ZERO,
        flash: 0.0,
        dying: None,
        phase2: false,
        walk_t: 0.0,
        walk_frame: false,
        seed: rng.range(0.0, 10.0),
    };

    let id = commands
        .spawn((
            enemy,
            Sprite { image, ..default() },
            Anchor::BOTTOM_CENTER,
            Transform::from_xyz(pos.x, pos.y, 10.0).with_scale(Vec3::new(scale, scale, 1.0)),
            YSort,
            FloorEntity,
        ))
        .id();
    commands.entity(id).with_children(|c| {
        c.spawn(fx::shadow_bundle(assets, shadow_w));
        if !boss {
            let y = sprite_h + 5.0;
            c.spawn((
                HpBar { owner: id, fill: false },
                Sprite { color: Color::srgba(0.05, 0.05, 0.08, 0.85), custom_size: Some(Vec2::new(BAR_W + 2.0, 5.0)), ..default() },
                Transform::from_xyz(0.0, y, 0.3),
                Visibility::Hidden,
            ));
            c.spawn((
                HpBar { owner: id, fill: true },
                Sprite { color: Color::srgb(0.9, 0.2, 0.2), custom_size: Some(Vec2::new(BAR_W, 3.0)), ..default() },
                Anchor::CENTER_LEFT,
                Transform::from_xyz(-BAR_W * 0.5, y, 0.31),
                Visibility::Hidden,
            ));
        }
    });
}

pub fn enemy_bar_system(enemies: Query<&Enemy>, mut bars: Query<(&HpBar, &mut Sprite, &mut Visibility)>) {
    for (bar, mut sprite, mut vis) in bars.iter_mut() {
        let Ok(en) = enemies.get(bar.owner) else { continue };
        let show = en.alive() && en.hp < en.max_hp;
        *vis = if show { Visibility::Inherited } else { Visibility::Hidden };
        if bar.fill {
            let pct = (en.hp / en.max_hp).clamp(0.0, 1.0);
            sprite.custom_size = Some(Vec2::new(BAR_W * pct, 3.0));
        }
    }
}

// ---------------------------------------------------------------------------
// Spawn markers & waves
// ---------------------------------------------------------------------------

/// A warning ring on the ground; the enemy claws its way out when the timer ends.
#[derive(Component)]
pub struct SpawnMarker {
    kind: EnemyKind,
    t: f32,
}

pub fn spawn_marker(commands: &mut Commands, assets: &GameAssets, kind: EnemyKind, pos: Vec2, delay: f32) {
    commands.spawn((
        SpawnMarker { kind, t: delay },
        Sprite { image: assets.ring.clone(), color: Color::srgba(0.75, 0.2, 0.9, 0.9), ..default() },
        Transform::from_xyz(pos.x, pos.y, 1.4).with_scale(Vec3::splat(0.2)),
        FloorEntity,
    ));
}

fn spawn_wave(commands: &mut Commands, assets: &GameAssets, arena: &Arena, rng: &mut Rng, depth: u32, wave_bonus: f32, avoid: Vec2) {
    let s = &cfg().scaling;
    let mut budget = s.wave_budget_base + s.wave_budget_per_depth * depth as f32 + wave_bonus;
    let mut menu: Vec<(EnemyKind, f32)> = vec![(EnemyKind::Hound, 1.0)];
    if depth >= 2 {
        menu.push((EnemyKind::Menos, 3.0));
    }
    if depth >= 4 {
        menu.push((EnemyKind::Bomber, 1.5));
    }
    if depth >= 5 {
        menu.push((EnemyKind::Alpha, 3.0));
    }
    if depth >= 7 {
        menu.push((EnemyKind::EliteMenos, 5.0));
    }

    let mut count = 0;
    let mut giants = 0;
    while budget >= 1.0 && count < 12 {
        let (kind, cost) = rng.pick(&menu);
        let giant = matches!(kind, EnemyKind::Menos | EnemyKind::EliteMenos);
        if cost > budget || (giant && giants >= 3) {
            // Fall back to the cheapest enemy so the budget always drains.
            spawn_marker(commands, assets, EnemyKind::Hound, arena.random_free(rng, avoid, 190.0), rng.range(0.7, 1.2));
            budget -= 1.0;
        } else {
            spawn_marker(commands, assets, kind, arena.random_free(rng, avoid, 190.0), rng.range(0.7, 1.2));
            budget -= cost;
            if giant {
                giants += 1;
            }
        }
        count += 1;
    }
}

pub fn floor_system(
    mut commands: Commands,
    clock: Res<Clock>,
    assets: Res<GameAssets>,
    arena: Res<Arena>,
    stats: Res<PlayerStats>,
    mut run: ResMut<Run>,
    mut sfx: ResMut<Sfx>,
    mut rng: ResMut<Rng>,
    mut players: Query<(&Transform, &mut Player)>,
    enemies: Query<&Enemy>,
    mut markers: Query<(Entity, &mut SpawnMarker, &mut Transform, &mut Sprite), Without<Player>>,
) {
    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    let Some((ptf, mut player)) = players.iter_mut().next() else { return };
    let ppos = ptf.translation.truncate();
    let depth = run.depth;

    let mut pending = 0;
    for (e, mut m, mut tf, mut sprite) in markers.iter_mut() {
        m.t -= dt;
        let grow = (tf.scale.x + dt * 0.9).min(1.0);
        tf.scale = Vec3::splat(grow);
        sprite.color.set_alpha(0.55 + 0.4 * (clock.t * 22.0).sin().abs());
        if m.t <= 0.0 {
            let pos = tf.translation.truncate();
            spawn_enemy(&mut commands, &assets, &mut rng, m.kind, pos, depth);
            fx::burst(&mut commands, &mut rng, pos + Vec2::new(0.0, 12.0), Color::srgb(0.6, 0.2, 0.8), 10, 160.0);
            commands.entity(e).despawn();
        } else {
            pending += 1;
        }
    }
    let alive = enemies.iter().filter(|e| e.alive()).count() + pending;

    let floor = &mut run.floor;
    if floor.cleared {
        floor.clear_t += dt;
        if floor.clear_t > 0.8 && !floor.portal_open {
            floor.portal_open = true;
            let pos = Vec2::new(0.0, 6.0);
            commands.spawn((
                Portal,
                Sprite { image: assets.portal.clone(), ..default() },
                Anchor::BOTTOM_CENTER,
                Transform::from_xyz(pos.x, pos.y, 10.0).with_scale(Vec3::new(0.2, 0.02, 1.0)),
                YSort,
                FloorEntity,
            ));
            fx::ground_ring(&mut commands, &assets, pos, Color::srgba(0.7, 0.4, 1.0, 0.9), 90.0, 0.6);
            sfx.play(Sound::Portal, 0.8);
        }
        return;
    }

    let mut cleared = false;
    if let Some(boss) = floor.boss {
        if !floor.boss_spawned {
            floor.wave_timer -= dt;
            if floor.wave_timer <= 0.0 {
                floor.boss_spawned = true;
                sfx.play(Sound::Boss, 1.0);
                let pos = Vec2::new(0.0, arena.half.y * 0.45);
                fx::flash_step(&mut commands, &assets, pos, Color::srgba(1.0, 1.0, 1.0, 0.9));
                fx::ground_ring(&mut commands, &assets, pos, Color::srgba(1.0, 0.3, 0.3, 0.9), 120.0, 0.5);
                spawn_enemy(&mut commands, &assets, &mut rng, EnemyKind::Boss(boss), pos, depth);
            }
        } else if alive == 0 {
            cleared = true;
        }
    } else {
        floor.wave_timer -= dt;
        if floor.waves_left > 0 {
            if floor.wave_timer <= 0.0 || (alive == 0 && floor.wave_timer < 19.3) {
                let bonus = if floor.wave_timer > 0.0 { 0.0 } else { 0.5 };
                floor.waves_left -= 1;
                floor.wave_timer = 20.0;
                sfx.play(Sound::Spawn, 0.6);
                spawn_wave(&mut commands, &assets, &arena, &mut rng, depth, bonus, ppos);
            }
        } else if alive == 0 {
            cleared = true;
        }
    }

    if cleared {
        floor.cleared = true;
        floor.clear_t = 0.0;
        if !player.dead {
            player.hp = (player.hp + 8.0).min(stats.max_hp);
        }
        if floor.boss.is_none() {
            run.show_banner("CLEARED", "A Garganta tears open", 1.8, Color::srgb(0.75, 0.6, 1.0));
        }
    }
}

// ---------------------------------------------------------------------------
// Projectiles fired by enemies
// ---------------------------------------------------------------------------

struct ShotStyle {
    image: Handle<Image>,
    color: Color,
    speed: f32,
    scale: f32,
    radius: f32,
    life: f32,
}

fn shot_style(assets: &GameAssets, kind: EnemyKind, act: Act) -> ShotStyle {
    let slow = matches!(act, Act::Ring { .. });
    let (color, fast, slow_speed) = match kind {
        EnemyKind::Menos => (Color::srgb(0.35, 1.0, 0.45), 350.0, 170.0),
        EnemyKind::EliteMenos => (Color::srgb(0.85, 0.45, 1.0), 320.0, 160.0),
        EnemyKind::Boss(BossId::Tosen) => (Color::srgb(0.75, 0.65, 1.0), 300.0, 165.0),
        EnemyKind::Boss(BossId::Gin) => (Color::srgb(0.75, 0.95, 1.0), 330.0, 180.0),
        EnemyKind::Boss(BossId::Grimmjow) => (Color::srgb(0.3, 0.6, 1.0), 420.0, 200.0),
        EnemyKind::Boss(BossId::Ulquiorra) => (Color::srgb(0.25, 0.95, 0.5), 440.0, 190.0),
        EnemyKind::Boss(BossId::Aizen) => (Color::srgb(0.8, 0.45, 1.0), 340.0, 175.0),
        _ => (Color::srgb(1.0, 0.5, 0.3), 300.0, 160.0),
    };
    let big = matches!(act, Act::Shot);
    // The hand-drawn Ceros keep their own colours; everything else is a tinted orb.
    let (image, color, scale) = match (kind, big) {
        (EnemyKind::Menos, true) => (assets.cero_green.clone(), Color::WHITE, 0.6),
        (EnemyKind::Boss(BossId::Ulquiorra), true) => (assets.cero_oscuras.clone(), Color::WHITE, 0.7),
        (_, true) => (assets.orb.clone(), color, 1.0),
        (_, false) => (assets.orb.clone(), color, 0.7),
    };
    ShotStyle {
        image,
        color,
        speed: if slow { slow_speed } else { fast },
        scale,
        radius: if big { 8.0 } else { 6.0 },
        life: if slow { 3.4 } else { 2.0 },
    }
}

fn fire(commands: &mut Commands, from: Vec2, dir: Vec2, st: &ShotStyle, damage: f32) {
    commands.spawn((
        EnemyShot { vel: dir * st.speed, life: st.life, damage, radius: st.radius },
        Sprite { image: st.image.clone(), color: st.color, ..default() },
        Transform::from_xyz(from.x, from.y, 21.0)
            .with_rotation(Quat::from_rotation_z(dir.to_angle()))
            .with_scale(Vec3::new(st.scale, st.scale, 1.0)),
        FloorEntity,
    ));
}

fn fire_line(commands: &mut Commands, from: Vec2, dir: Vec2, damage: f32) {
    commands.spawn((
        EnemyShot { vel: dir * 980.0, life: 0.75, damage, radius: 7.0 },
        Sprite { color: Color::srgb(0.9, 0.98, 1.0), custom_size: Some(Vec2::new(70.0, 4.0)), ..default() },
        Transform::from_xyz(from.x, from.y, 21.0).with_rotation(Quat::from_rotation_z(dir.to_angle())),
        FloorEntity,
    ));
}

// ---------------------------------------------------------------------------
// AI
// ---------------------------------------------------------------------------

struct Ctx {
    body: Vec2,
    feet: Vec2,
    /// Unit vector from this enemy's body to the player's body.
    to_player: Vec2,
    dist: f32,
    others: usize,
}

fn begin(en: &mut Enemy, commands: &mut Commands, assets: &GameAssets, ctx: &Ctx, time: f32, act: Act) {
    en.ai = Ai::Windup { t: time, total: time, act };
    en.dir = ctx.to_player;
    en.hit_player = false;
    en.facing = facing_of(ctx.to_player);
    en.flip = ctx.to_player.x < 0.0;
    match act {
        Act::Line => fx::warn_line(commands, ctx.body, en.dir, 640.0, time, Color::srgba(1.0, 0.25, 0.25, 0.8)),
        Act::Lunge { speed, dur } => {
            fx::warn_line(commands, ctx.feet + Vec2::new(0.0, 4.0), en.dir, speed * dur + 20.0, time, Color::srgba(1.0, 0.3, 0.2, 0.45))
        }
        Act::Explode => fx::ground_ring(commands, assets, ctx.feet, Color::srgba(1.0, 0.25, 0.15, 0.9), 72.0, time),
        _ => {}
    }
}

/// Decide what to do while chasing. Returns the desired velocity.
fn think(en: &mut Enemy, commands: &mut Commands, assets: &GameAssets, rng: &mut Rng, ctx: &Ctx, t: f32) -> Vec2 {
    let to = ctx.to_player;
    let perp = Vec2::new(-to.y, to.x);
    let dist = ctx.dist;
    let p2 = en.phase2;
    match en.kind {
        EnemyKind::Hound | EnemyKind::Alpha => {
            let alpha = en.kind == EnemyKind::Alpha;
            if dist < 150.0 && en.cd[0] <= 0.0 {
                en.cd[0] = rng.range(1.7, 2.5);
                en.chain = if alpha { 1 } else { 0 };
                begin(en, commands, assets, ctx, 0.42, Act::Lunge { speed: if alpha { 440.0 } else { 400.0 }, dur: 0.28 });
                return Vec2::ZERO;
            }
            // Weave a little so packs don't run in a straight conga line.
            (to + perp * (t * 2.3 + en.seed).sin() * 0.45).normalize_or_zero() * en.speed
        }
        EnemyKind::Bomber => {
            if dist < 54.0 {
                begin(en, commands, assets, ctx, 0.55, Act::Explode);
                return Vec2::ZERO;
            }
            (to + perp * (t * 3.1 + en.seed).sin() * 0.3).normalize_or_zero() * en.speed
        }
        EnemyKind::Menos | EnemyKind::EliteMenos => {
            if en.cd[0] <= 0.0 && dist < 480.0 {
                en.cd[0] = rng.range(2.8, 3.8);
                let act = if en.kind == EnemyKind::EliteMenos {
                    if rng.chance(0.35) { Act::Ring { n: 10 } } else { Act::Spread { n: 3, arc: 0.5 } }
                } else {
                    Act::Shot
                };
                begin(en, commands, assets, ctx, 0.9, act);
                return Vec2::ZERO;
            }
            if dist > 290.0 { to * en.speed } else { Vec2::ZERO }
        }
        EnemyKind::Boss(BossId::Tosen) => {
            if en.cd[1] <= 0.0 && dist < 440.0 {
                en.cd[1] = if p2 { 4.2 } else { 5.2 };
                en.chain = if p2 { 1 } else { 0 };
                begin(en, commands, assets, ctx, 0.6, Act::Ring { n: if p2 { 14 } else { 10 } });
                Vec2::ZERO
            } else if en.cd[0] <= 0.0 && dist < 340.0 {
                en.cd[0] = if p2 { 2.1 } else { 2.9 };
                en.chain = if p2 { 2 } else { 1 };
                begin(en, commands, assets, ctx, 0.5, Act::Lunge { speed: 580.0, dur: 0.26 });
                Vec2::ZERO
            } else if dist > 90.0 {
                to * en.speed
            } else {
                Vec2::ZERO
            }
        }
        EnemyKind::Boss(BossId::Gin) => {
            if en.cd[0] <= 0.0 && dist < 640.0 {
                en.cd[0] = if p2 { 2.1 } else { 2.7 };
                en.chain = if p2 { 2 } else { 0 };
                begin(en, commands, assets, ctx, 0.65, Act::Line);
                return Vec2::ZERO;
            }
            if en.cd[1] <= 0.0 && dist < 400.0 {
                en.cd[1] = 3.6;
                begin(en, commands, assets, ctx, 0.4, Act::Spread { n: if p2 { 7 } else { 5 }, arc: 1.0 });
                return Vec2::ZERO;
            }
            // Circle at mid range, switching direction now and then.
            if en.cd[2] <= 0.0 {
                en.cd[2] = rng.range(1.4, 3.0);
                en.strafe = -en.strafe;
            }
            let radial = if dist > 290.0 { 1.0 } else if dist < 200.0 { -1.0 } else { 0.0 };
            (to * radial + perp * en.strafe * 0.9).normalize_or_zero() * en.speed
        }
        EnemyKind::Boss(BossId::Grimmjow) => {
            if en.cd[0] <= 0.0 && dist < 330.0 {
                en.cd[0] = if p2 { 1.9 } else { 2.5 };
                en.chain = if p2 { 2 } else { 1 };
                begin(en, commands, assets, ctx, 0.36, Act::Lunge { speed: 560.0, dur: 0.3 });
                Vec2::ZERO
            } else if en.cd[1] <= 0.0 && dist < 480.0 && dist > 110.0 {
                en.cd[1] = if p2 { 2.3 } else { 3.1 };
                let act = if p2 { Act::Spread { n: 5, arc: 0.7 } } else { Act::Shot };
                begin(en, commands, assets, ctx, 0.4, act);
                Vec2::ZERO
            } else {
                to * en.speed * if p2 { 1.3 } else { 1.0 }
            }
        }
        EnemyKind::Boss(BossId::Ulquiorra) => {
            if en.cd[0] <= 0.0 {
                en.cd[0] = if p2 { 2.6 } else { 3.3 };
                en.follow = Some(if p2 { Act::Ring { n: 16 } } else { Act::Shot });
                begin(en, commands, assets, ctx, 0.3, Act::Teleport);
                Vec2::ZERO
            } else if en.cd[1] <= 0.0 && dist < 540.0 {
                en.cd[1] = if p2 { 2.7 } else { 3.7 };
                en.chain = 2;
                begin(en, commands, assets, ctx, 0.45, Act::Shot);
                Vec2::ZERO
            } else if dist > 150.0 {
                to * en.speed
            } else {
                Vec2::ZERO
            }
        }
        EnemyKind::Boss(BossId::Aizen) => {
            if en.cd[2] <= 0.0 && ctx.others < 5 {
                en.cd[2] = if p2 { 9.0 } else { 12.0 };
                begin(en, commands, assets, ctx, 0.8, Act::Summon);
                Vec2::ZERO
            } else if en.cd[0] <= 0.0 {
                en.cd[0] = if p2 { 4.4 } else { 5.6 };
                en.chain = if p2 { 5 } else { 3 };
                begin(en, commands, assets, ctx, 0.7, Act::Ring { n: 12 });
                Vec2::ZERO
            } else if en.cd[1] <= 0.0 {
                en.cd[1] = if p2 { 2.5 } else { 3.5 };
                en.follow = Some(Act::Spread { n: if p2 { 7 } else { 5 }, arc: 0.9 });
                begin(en, commands, assets, ctx, 0.35, Act::Teleport);
                Vec2::ZERO
            } else if dist > 210.0 {
                to * en.speed
            } else {
                Vec2::ZERO
            }
        }
    }
}

fn recover_time(kind: EnemyKind) -> f32 {
    match kind {
        EnemyKind::Hound | EnemyKind::Alpha => 0.55,
        EnemyKind::Menos | EnemyKind::EliteMenos => 0.6,
        EnemyKind::Boss(BossId::Tosen) | EnemyKind::Boss(BossId::Ulquiorra) | EnemyKind::Boss(BossId::Aizen) => 0.65,
        _ => 0.5,
    }
}

/// Called when an act finishes: chain it, run the queued follow-up, or rest.
fn after_act(en: &mut Enemy, commands: &mut Commands, assets: &GameAssets, ctx: &Ctx, act: Act, total: f32) {
    if en.chain > 0 {
        en.chain -= 1;
        begin(en, commands, assets, ctx, (total * 0.6).max(0.24), act);
    } else if let Some(next) = en.follow.take() {
        begin(en, commands, assets, ctx, 0.45, next);
    } else {
        en.ai = Ai::Recover { t: recover_time(en.kind) };
    }
}

pub fn enemy_ai_system(
    mut commands: Commands,
    clock: Res<Clock>,
    arena: Res<Arena>,
    assets: Res<GameAssets>,
    mut rng: ResMut<Rng>,
    mut shake: ResMut<ScreenShake>,
    mut sfx: ResMut<Sfx>,
    mut hits: ResMut<PlayerHits>,
    players: Query<(&Transform, &Player), Without<Enemy>>,
    mut enemies: Query<(Entity, &mut Transform, &mut Enemy)>,
) {
    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    let Some((ptf, player)) = players.iter().next() else { return };
    let player_feet = ptf.translation.truncate();
    let player_body = player_feet + BODY;

    let others: Vec<(Entity, Vec2, f32)> = enemies
        .iter()
        .filter(|(_, _, e)| e.alive())
        .map(|(e, tf, en)| (e, tf.translation.truncate(), en.radius))
        .collect();

    for (entity, mut tf, mut en) in enemies.iter_mut() {
        let en = &mut *en;
        if let Some(t) = en.dying.as_mut() {
            *t += dt;
            if *t > 0.35 {
                commands.entity(entity).despawn();
            }
            continue;
        }

        let mut pos = tf.translation.truncate();
        let body = pos + en.body();
        let delta = player_body - body;
        let dist = delta.length();
        let ctx = Ctx {
            body,
            feet: pos,
            to_player: delta.normalize_or(Vec2::NEG_Y),
            dist,
            others: others.len(),
        };

        en.flash -= dt;
        for cd in en.cd.iter_mut() {
            *cd -= dt;
        }
        if en.is_boss() && !en.phase2 && en.hp < en.max_hp * 0.5 {
            en.phase2 = true;
            shake.add(0.5);
            sfx.play(Sound::Boss, 0.9);
            fx::ground_ring(&mut commands, &assets, pos, Color::srgba(1.0, 0.2, 0.2, 0.9), 170.0, 0.5);
            fx::burst(&mut commands, &mut rng, body, Color::srgb(1.0, 0.3, 0.3), 24, 300.0);
        }

        let mut vel = Vec2::ZERO;
        match en.ai {
            Ai::Chase => {
                if !player.dead {
                    vel = think(en, &mut commands, &assets, &mut rng, &ctx, clock.t);
                }
                if matches!(en.ai, Ai::Chase) {
                    let look = if vel.length_squared() > 1.0 && !en.is_boss() { vel } else { delta };
                    en.facing = facing_of(look);
                    if look.x.abs() > 4.0 {
                        en.flip = look.x < 0.0;
                    }
                }
            }
            Ai::Windup { t, total, act } => {
                let t = t - dt;
                if t > 0.0 {
                    en.ai = Ai::Windup { t, total, act };
                } else {
                    let dmg = en.damage;
                    match act {
                        Act::Lunge { speed, dur } => {
                            en.ai = Ai::Dash { t: dur, speed };
                            sfx.play(Sound::Lunge, 0.5);
                            fx::flash_step(&mut commands, &assets, pos, Color::srgba(1.0, 0.8, 0.7, 0.6));
                        }
                        Act::Explode => {
                            fx::ground_ring(&mut commands, &assets, pos, Color::srgba(1.0, 0.6, 0.2, 1.0), 80.0, 0.3);
                            fx::burst(&mut commands, &mut rng, body, Color::srgb(1.0, 0.6, 0.2), 22, 300.0);
                            shake.add(0.3);
                            sfx.play(Sound::Explode, 0.8);
                            if dist < 74.0 {
                                hits.0.push(PlayerHit { amount: dmg });
                            }
                            en.dying = Some(0.0);
                        }
                        Act::Shot => {
                            sfx.play(Sound::Cero, 0.55);
                            fire(&mut commands, body, ctx.to_player, &shot_style(&assets, en.kind, act), dmg);
                        }
                        Act::Spread { n, arc } => {
                            sfx.play(Sound::Cero, 0.55);
                            let st = shot_style(&assets, en.kind, act);
                            let base = ctx.to_player.to_angle();
                            for i in 0..n {
                                let f = if n > 1 { i as f32 / (n - 1) as f32 - 0.5 } else { 0.0 };
                                fire(&mut commands, body, Vec2::from_angle(base + f * arc), &st, dmg);
                            }
                        }
                        Act::Ring { n } => {
                            let st = shot_style(&assets, en.kind, act);
                            let off = en.step as f32 * 0.29;
                            en.step += 1;
                            for i in 0..n {
                                let a = off + i as f32 / n as f32 * std::f32::consts::TAU;
                                fire(&mut commands, body, Vec2::from_angle(a), &st, dmg * 0.8);
                            }
                            shake.add(0.12);
                            sfx.play(Sound::Cero, 0.6);
                        }
                        Act::Line => {
                            fire_line(&mut commands, body, en.dir, dmg * 1.2);
                            shake.add(0.15);
                            sfx.play(Sound::Thrust, 0.8);
                        }
                        Act::Teleport => {
                            sfx.play(Sound::Dash, 0.6);
                            fx::flash_step(&mut commands, &assets, pos, Color::srgba(0.8, 1.0, 0.9, 0.8));
                            let dest = player_feet + rng.dir() * rng.range(120.0, 180.0);
                            pos = arena.resolve(dest, en.radius);
                            fx::flash_step(&mut commands, &assets, pos, Color::srgba(0.8, 1.0, 0.9, 0.8));
                        }
                        Act::Summon => {
                            let n = if en.phase2 { 3 } else { 2 };
                            for _ in 0..n {
                                let kind = if rng.chance(0.3) { EnemyKind::Bomber } else { EnemyKind::Hound };
                                let p = arena.resolve(pos + rng.dir() * rng.range(60.0, 120.0), 16.0);
                                spawn_marker(&mut commands, &assets, kind, p, 0.7);
                            }
                        }
                    }
                    // Lunges and explosions set their own next state; everything else resolves here.
                    if !matches!(act, Act::Lunge { .. } | Act::Explode) {
                        // Re-aim follow-ups from wherever we are now (matters after a teleport).
                        let body = pos + en.body();
                        let d = player_body - body;
                        let ctx = Ctx { body, feet: pos, to_player: d.normalize_or(Vec2::NEG_Y), dist: d.length(), ..ctx };
                        after_act(en, &mut commands, &assets, &ctx, act, total);
                    }
                }
            }
            Ai::Dash { t, speed } => {
                vel = en.dir * speed;
                if !en.hit_player && dist < en.radius + PLAYER_RADIUS + 6.0 {
                    en.hit_player = true;
                    hits.0.push(PlayerHit { amount: en.damage });
                }
                let t = t - dt;
                if t > 0.0 {
                    en.ai = Ai::Dash { t, speed };
                } else {
                    let act = Act::Lunge { speed, dur: 0.28 };
                    after_act(en, &mut commands, &assets, &ctx, act, 0.45);
                }
            }
            Ai::Recover { t } => {
                let t = t - dt;
                en.ai = if t > 0.0 { Ai::Recover { t } } else { Ai::Chase };
            }
        }

        // Keep the pack from stacking on one spot.
        for (other, opos, orad) in &others {
            if *other == entity {
                continue;
            }
            let d = pos - *opos;
            let min = (en.radius + orad) * 0.9;
            let len = d.length();
            if len < min && len > 0.01 {
                vel += d / len * 70.0 * (1.0 - len / min);
            }
        }

        if vel.length_squared() > 4.0 {
            en.walk_t += dt;
            if en.walk_t > 0.3 {
                en.walk_t = 0.0;
                en.walk_frame = !en.walk_frame;
            }
        }

        pos += (vel + en.knock) * dt;
        en.knock *= (1.0 - 8.0 * dt).max(0.0);
        pos = arena.resolve(pos, en.radius * 0.6);
        tf.translation.x = pos.x;
        tf.translation.y = pos.y;
    }
}

// ---------------------------------------------------------------------------
// Sprites & tint
// ---------------------------------------------------------------------------

pub fn enemy_animation_system(assets: Res<GameAssets>, clock: Res<Clock>, mut q: Query<(&Enemy, &mut Sprite)>) {
    use Facing::*;
    let a = &*assets;
    for (en, mut sprite) in q.iter_mut() {
        let hound = matches!(en.kind, EnemyKind::Hound | EnemyKind::Alpha | EnemyKind::Bomber);
        let step = en.walk_frame;
        let busy = !matches!(en.ai, Ai::Chase | Ai::Recover { .. });
        let image = match en.kind {
            EnemyKind::Hound | EnemyKind::Alpha | EnemyKind::Bomber => match en.facing {
                Up => &a.hound_up,
                _ => &a.hound_right,
            },
            EnemyKind::Menos | EnemyKind::EliteMenos => match en.facing {
                Up => &a.menos_back,
                Down => if step { &a.menos_front } else { &a.menos_down },
                _ => &a.menos_right,
            },
            EnemyKind::Boss(BossId::Tosen) => match en.facing {
                Up => &a.tosen_up,
                Down => &a.tosen_down,
                _ => &a.tosen_right,
            },
            EnemyKind::Boss(BossId::Gin) => match en.facing {
                Up => &a.gin_up,
                Down => &a.gin_down,
                _ => if busy { &a.gin_right_stance } else { &a.gin_right },
            },
            EnemyKind::Boss(BossId::Grimmjow) => match en.facing {
                Up => if step { &a.grimmjow_up_walk } else { &a.grimmjow_up },
                Down => if step && !busy { &a.grimmjow_down_walk } else { &a.grimmjow_down },
                _ => if en.phase2 { &a.grimmjow_pantera_right } else { &a.grimmjow_right },
            },
            EnemyKind::Boss(BossId::Ulquiorra) => match en.facing {
                Up => if step { &a.ulquiorra_up_walk } else { &a.ulquiorra_up },
                Down => &a.ulquiorra_down,
                _ => if step { &a.ulquiorra_right_walk } else { &a.ulquiorra_right },
            },
            EnemyKind::Boss(BossId::Aizen) => &a.aizen_down,
        };
        if sprite.image != *image {
            sprite.image = image.clone();
        }
        // The hound's side sprite also stands in for "down", so mirror it by where the player is.
        sprite.flip_x = match en.facing {
            Left => true,
            Right => false,
            Down => hound && en.flip,
            Up => false,
        };

        let base = match en.kind {
            EnemyKind::Alpha => Vec3::new(1.0, 0.6, 0.55),
            EnemyKind::Bomber => Vec3::new(0.6, 1.0, 0.5),
            EnemyKind::EliteMenos => Vec3::new(0.85, 0.62, 1.0),
            EnemyKind::Boss(_) if en.phase2 => Vec3::new(1.0, 0.82, 0.82),
            _ => Vec3::ONE,
        };
        let mut rgb = base;
        let mut alpha = 1.0;
        if let Some(t) = en.dying {
            rgb = Vec3::new(1.0, 0.5, 0.5);
            alpha = (1.0 - t / 0.35).clamp(0.0, 1.0);
        } else if en.flash > 0.0 {
            rgb = Vec3::new(1.0, 0.35, 0.35);
        } else if let Ai::Windup { t, total, act } = en.ai {
            // Pulse toward a warning colour, faster as the attack gets close.
            let warn = match act {
                Act::Lunge { .. } | Act::Explode | Act::Line => Vec3::new(1.0, 0.3, 0.2),
                Act::Teleport => Vec3::new(0.6, 1.0, 0.8),
                _ => Vec3::new(1.0, 0.85, 0.3),
            };
            let progress = 1.0 - (t / total).clamp(0.0, 1.0);
            let pulse = (clock.t * (18.0 + 30.0 * progress)).sin() * 0.5 + 0.5;
            rgb = base.lerp(warn, 0.35 + 0.65 * pulse * progress.max(0.3));
            if matches!(act, Act::Teleport) {
                alpha = 1.0 - progress * 0.7;
            }
        }
        sprite.color = Color::srgba(rgb.x, rgb.y, rgb.z, alpha);
    }
}
