//! Projectiles, damage resolution for both sides, and pickups.

use bevy::prelude::*;

use crate::arena::Arena;
use crate::assets::GameAssets;
use crate::config::cfg;
use crate::dev::DevFlags;
use crate::enemy::{Enemy, EnemyKind};
use crate::fx::{self, FloorEntity, ScreenShake};
use crate::game::{BossId, Clock, PlayerStats, Run};
use crate::player::{Player, BODY, PLAYER_RADIUS};
use crate::rng::Rng;
use crate::sfx::{Sfx, Sound};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    Melee,
    Getsuga,
    Other,
}

pub struct Hit {
    pub target: Entity,
    pub amount: f32,
    pub knock: Vec2,
    pub crit: bool,
    pub kind: HitKind,
}

/// Damage dealt to enemies this frame, resolved by `apply_damage_system`.
#[derive(Resource, Default)]
pub struct DamageQueue(pub Vec<Hit>);

pub struct PlayerHit {
    pub amount: f32,
}

/// Damage aimed at the player this frame, resolved by `player_damage_system`.
#[derive(Resource, Default)]
pub struct PlayerHits(pub Vec<PlayerHit>);

#[derive(Component)]
pub struct PlayerShot {
    pub vel: Vec2,
    pub life: f32,
    pub damage: f32,
    pub crit: bool,
    pub pierce: u32,
    pub radius: f32,
    pub explosive: bool,
    pub hit: Vec<Entity>,
}

#[derive(Component)]
pub struct EnemyShot {
    pub vel: Vec2,
    pub life: f32,
    pub damage: f32,
    pub radius: f32,
}

#[derive(Component)]
pub enum Pickup {
    Soul(u32),
    Heal(f32),
}

#[derive(Component)]
pub struct PickupMotion {
    pub vel: Vec2,
    pub age: f32,
}

#[derive(Component)]
pub struct Portal;

// ---------------------------------------------------------------------------
// Player projectiles
// ---------------------------------------------------------------------------

pub fn player_shot_system(
    mut commands: Commands,
    clock: Res<Clock>,
    arena: Res<Arena>,
    assets: Res<GameAssets>,
    mut hits: ResMut<DamageQueue>,
    mut shots: Query<(Entity, &mut Transform, &mut PlayerShot, &mut Sprite)>,
    enemies: Query<(Entity, &Transform, &Enemy), Without<PlayerShot>>,
) {
    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    for (se, mut tf, mut shot, mut sprite) in shots.iter_mut() {
        tf.translation.x += shot.vel.x * dt;
        tf.translation.y += shot.vel.y * dt;
        shot.life -= dt;
        let pos = tf.translation.truncate();
        if shot.life < 0.2 {
            sprite.color.set_alpha((shot.life / 0.2).clamp(0.0, 1.0));
        }

        let mut dead = shot.life <= 0.0;
        // Shots fly at body height; test the wall against the ground point below them.
        if !dead && arena.shot_blocked(pos - BODY) {
            dead = true;
            fx::hit_spark(&mut commands, &assets, pos, sprite.color, 0.8);
        }

        if !dead {
            for (ee, et, en) in enemies.iter() {
                if !en.alive() || shot.hit.contains(&ee) {
                    continue;
                }
                let ep = et.translation.truncate() + en.body();
                if ep.distance(pos) < shot.radius + en.radius {
                    shot.hit.push(ee);
                    let dir = shot.vel.normalize_or_zero();
                    hits.0.push(Hit { target: ee, amount: shot.damage, knock: dir * 190.0, crit: shot.crit, kind: HitKind::Getsuga });
                    if shot.explosive {
                        fx::ground_ring(&mut commands, &assets, pos - BODY, Color::srgba(1.0, 0.3, 0.3, 0.9), 80.0, 0.3);
                        for (oe, ot, on) in enemies.iter() {
                            if oe == ee || !on.alive() {
                                continue;
                            }
                            let d = ot.translation.truncate() + on.body() - pos;
                            if d.length() < 80.0 + on.radius {
                                hits.0.push(Hit {
                                    target: oe,
                                    amount: shot.damage * 0.6,
                                    knock: d.normalize_or_zero() * 160.0,
                                    crit: false,
                                    kind: HitKind::Other,
                                });
                            }
                        }
                    }
                    if shot.pierce == 0 {
                        dead = true;
                        break;
                    }
                    shot.pierce -= 1;
                }
            }
        }

        if dead {
            commands.entity(se).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// Enemy projectiles
// ---------------------------------------------------------------------------

pub fn enemy_shot_system(
    mut commands: Commands,
    clock: Res<Clock>,
    arena: Res<Arena>,
    assets: Res<GameAssets>,
    mut hits: ResMut<PlayerHits>,
    mut shots: Query<(Entity, &mut Transform, &mut EnemyShot, &mut Sprite)>,
    players: Query<&Transform, (With<Player>, Without<EnemyShot>)>,
) {
    let dt = clock.dt;
    if dt <= 0.0 {
        return;
    }
    let Some(pt) = players.iter().next() else { return };
    let body = pt.translation.truncate() + BODY;
    for (e, mut tf, mut shot, mut sprite) in shots.iter_mut() {
        tf.translation.x += shot.vel.x * dt;
        tf.translation.y += shot.vel.y * dt;
        shot.life -= dt;
        let pos = tf.translation.truncate();
        if shot.life < 0.25 {
            sprite.color.set_alpha((shot.life / 0.25).clamp(0.0, 1.0));
        }
        if shot.life <= 0.0 {
            commands.entity(e).despawn();
        } else if arena.shot_blocked(pos - BODY) {
            fx::hit_spark(&mut commands, &assets, pos, sprite.color, 0.6);
            commands.entity(e).despawn();
        } else if pos.distance(body) < shot.radius + PLAYER_RADIUS {
            hits.0.push(PlayerHit { amount: shot.damage });
            fx::hit_spark(&mut commands, &assets, pos, sprite.color, 0.9);
            commands.entity(e).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// Damage → enemies
// ---------------------------------------------------------------------------

fn soul_value(kind: EnemyKind) -> u32 {
    match kind {
        EnemyKind::Hound => 3,
        EnemyKind::Bomber => 4,
        EnemyKind::Alpha => 9,
        EnemyKind::Menos => 9,
        EnemyKind::EliteMenos => 16,
        EnemyKind::Boss(_) => 80,
    }
}

fn drop_pickup(commands: &mut Commands, assets: &GameAssets, rng: &mut Rng, pos: Vec2, pickup: Pickup) {
    let image = match pickup {
        Pickup::Soul(_) => assets.soul.clone(),
        Pickup::Heal(_) => assets.heal.clone(),
    };
    commands.spawn((
        pickup,
        PickupMotion { vel: rng.dir() * rng.range(40.0, 150.0), age: 0.0 },
        Sprite { image, ..default() },
        Transform::from_xyz(pos.x, pos.y, 18.0),
        FloorEntity,
    ));
}

pub fn apply_damage_system(
    mut commands: Commands,
    assets: Res<GameAssets>,
    mut queue: ResMut<DamageQueue>,
    mut run: ResMut<Run>,
    mut stats: ResMut<PlayerStats>,
    mut clock: ResMut<Clock>,
    mut shake: ResMut<ScreenShake>,
    mut sfx: ResMut<Sfx>,
    mut rng: ResMut<Rng>,
    mut enemies: Query<(Entity, &Transform, &mut Enemy)>,
    mut players: Query<&mut Player>,
    shots: Query<Entity, With<EnemyShot>>,
) {
    if queue.0.is_empty() {
        return;
    }
    let Some(mut player) = players.iter_mut().next() else {
        queue.0.clear();
        return;
    };
    let c = &cfg().player;
    let mut melee_rei = 0;
    let mut boss_died = false;

    for hit in queue.0.drain(..) {
        let Ok((_, tf, mut en)) = enemies.get_mut(hit.target) else { continue };
        if !en.alive() {
            continue;
        }
        let pos = tf.translation.truncate();
        let body = pos + en.body();

        en.hp -= hit.amount;
        en.flash = 0.1;
        let resist = en.knock_resist();
        en.knock += hit.knock * resist;

        // Feedback
        let color = if hit.crit { Color::srgb(1.0, 0.85, 0.2) } else { Color::srgb(1.0, 1.0, 1.0) };
        fx::damage_number(&mut commands, &mut rng, body + Vec2::new(0.0, 14.0), format!("{:.0}", hit.amount), color, hit.crit);
        fx::hit_spark(&mut commands, &assets, body, Color::srgb(1.0, 0.85, 0.5), if hit.crit { 1.2 } else { 0.8 });
        sfx.play(if hit.crit { Sound::Crit } else { Sound::Hit }, 0.6);
        match hit.kind {
            HitKind::Melee => clock.stop(if hit.crit { 0.05 } else { 0.028 }),
            HitKind::Getsuga => clock.stop(0.02),
            HitKind::Other => {}
        }

        // Resource gains
        let gauge = match hit.kind {
            HitKind::Melee => 1.0,
            HitKind::Getsuga => 1.5,
            HitKind::Other => 0.4,
        };
        player.add_gauge(gauge * c.mask_gain_per_hit * stats.mask_gain);
        if hit.kind == HitKind::Melee && melee_rei < 4 {
            melee_rei += 1;
            player.rei = (player.rei + stats.rei_per_hit).min(stats.max_rei);
        }

        if en.hp > 0.0 {
            continue;
        }

        // Death
        en.dying = Some(0.0);
        run.kills += 1;
        player.add_gauge(2.5 * c.mask_gain_per_hit * stats.mask_gain);
        if stats.heal_on_kill > 0.0 {
            player.hp = (player.hp + stats.heal_on_kill).min(stats.max_hp);
        }
        let value = (soul_value(en.kind) as f32 * stats.soul_mult).round() as u32;
        let orbs = (value / 3).clamp(1, 12);
        for i in 0..orbs {
            let v = value / orbs + if i == 0 { value % orbs } else { 0 };
            drop_pickup(&mut commands, &assets, &mut rng, body, Pickup::Soul(v));
        }
        let heal_chance = match en.kind {
            EnemyKind::Hound | EnemyKind::Bomber => 0.05,
            EnemyKind::Boss(_) => 0.0,
            _ => 0.16,
        };
        if rng.chance(heal_chance) {
            drop_pickup(&mut commands, &assets, &mut rng, body, Pickup::Heal(12.0));
        }
        fx::burst(&mut commands, &mut rng, body, en.kind.blood_color(), 14, 220.0);
        shake.add(0.12);
        sfx.play(Sound::Kill, 0.6);

        if let EnemyKind::Boss(id) = en.kind {
            boss_died = true;
            shake.add(0.8);
            sfx.play(Sound::Explode, 1.0);
            clock.stop(0.35);
            fx::ground_ring(&mut commands, &assets, pos, Color::srgba(1.0, 1.0, 1.0, 0.9), 220.0, 0.6);
            fx::burst(&mut commands, &mut rng, body, Color::WHITE, 40, 420.0);
            player.hp = (player.hp + stats.max_hp * 0.35).min(stats.max_hp);
            for _ in 0..3 {
                drop_pickup(&mut commands, &assets, &mut rng, body, Pickup::Heal(10.0));
            }
            if !stats.bankai && id == BossId::Tosen {
                stats.bankai = true;
                sfx.play(Sound::Bankai, 1.0);
                run.show_banner("BANKAI", "Tensa Zangetsu: faster, sharper, permanent", 3.2, Color::srgb(1.0, 0.25, 0.25));
            } else if run.depth == cfg().game.final_depth && !run.endless {
                run.show_banner("LAS NOCHES HAS FALLEN", "Step through to finish the run", 3.5, Color::srgb(1.0, 0.85, 0.3));
            } else {
                run.show_banner("DEFEATED", "", 2.2, Color::srgb(1.0, 0.85, 0.3));
            }
        }
    }

    if boss_died {
        // The boss's summons and bullets go with them.
        for (_, tf, mut en) in enemies.iter_mut() {
            if en.alive() {
                en.dying = Some(0.0);
                fx::burst(&mut commands, &mut rng, tf.translation.truncate() + en.body(), en.kind.blood_color(), 10, 200.0);
            }
        }
        for e in shots.iter() {
            commands.entity(e).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// Damage → player
// ---------------------------------------------------------------------------

pub fn player_damage_system(
    mut commands: Commands,
    assets: Res<GameAssets>,
    flags: Res<DevFlags>,
    mut queue: ResMut<PlayerHits>,
    mut run: ResMut<Run>,
    mut stats: ResMut<PlayerStats>,
    mut clock: ResMut<Clock>,
    mut shake: ResMut<ScreenShake>,
    mut sfx: ResMut<Sfx>,
    mut rng: ResMut<Rng>,
    mut players: Query<(&Transform, &mut Player)>,
    mut enemies: Query<(&Transform, &mut Enemy), Without<Player>>,
    shots: Query<Entity, With<EnemyShot>>,
) {
    let Some((tf, mut p)) = players.iter_mut().next() else {
        queue.0.clear();
        return;
    };
    let pos = tf.translation.truncate();
    for hit in queue.0.drain(..) {
        if p.dead || p.iframes > 0.0 {
            continue;
        }
        let depth_scale = 1.0 + cfg().scaling.damage_per_depth * run.depth.saturating_sub(1) as f32;
        let amount = (hit.amount * depth_scale * stats.armor).max(1.0);
        if !flags.god {
            p.hp -= amount;
        }
        p.iframes = cfg().player.hit_iframes;
        p.hurt_t = cfg().player.hit_iframes;
        shake.add(0.45);
        sfx.play(Sound::Hurt, 0.9);
        clock.stop(0.07);
        fx::damage_number(&mut commands, &mut rng, pos + BODY + Vec2::new(0.0, 22.0), format!("-{amount:.0}"), Color::srgb(1.0, 0.3, 0.3), true);
        fx::burst(&mut commands, &mut rng, pos + BODY, Color::srgb(0.9, 0.1, 0.1), 8, 180.0);

        if p.hp > 0.0 {
            continue;
        }
        if stats.revives > 0 {
            stats.revives -= 1;
            p.hp = stats.max_hp * 0.4;
            p.iframes = 2.0;
            p.hurt_t = 2.0;
            run.show_banner("SECOND WIND", "", 1.8, Color::srgb(0.6, 1.0, 0.7));
            fx::ground_ring(&mut commands, &assets, pos, Color::srgba(0.6, 1.0, 0.7, 0.9), 200.0, 0.5);
            for (et, mut en) in enemies.iter_mut() {
                let d = et.translation.truncate() - pos;
                if d.length() < 220.0 {
                    let resist = en.knock_resist();
                    en.knock += d.normalize_or_zero() * 420.0 * resist;
                }
            }
            for e in shots.iter() {
                commands.entity(e).despawn();
            }
        } else {
            p.hp = 0.0;
            p.dead = true;
            run.death_t = 0.0;
            sfx.play(Sound::Death, 1.0);
            shake.add(1.0);
            clock.stop(0.4);
            fx::burst(&mut commands, &mut rng, pos + BODY, Color::srgb(0.9, 0.1, 0.1), 30, 320.0);
        }
    }
}

// ---------------------------------------------------------------------------
// Pickups & portal
// ---------------------------------------------------------------------------

pub fn pickup_system(
    mut commands: Commands,
    clock: Res<Clock>,
    arena: Res<Arena>,
    stats: Res<PlayerStats>,
    mut run: ResMut<Run>,
    mut sfx: ResMut<Sfx>,
    mut rng: ResMut<Rng>,
    mut players: Query<(&Transform, &mut Player)>,
    mut pickups: Query<(Entity, &Pickup, &mut PickupMotion, &mut Transform), Without<Player>>,
) {
    let dt = clock.dt;
    let Some((pt, mut p)) = players.iter_mut().next() else { return };
    if p.dead {
        return;
    }
    let target = pt.translation.truncate() + Vec2::new(0.0, 14.0);
    for (e, pickup, mut m, mut tf) in pickups.iter_mut() {
        m.age += dt;
        let mut pos = tf.translation.truncate();
        let d = target - pos;
        let dist = d.length();
        // Scatter first, then home in once close (or once the floor is clear).
        let magnet = m.age > 0.35 && (dist < 95.0 || run.floor.cleared);
        if magnet {
            let pull = if run.floor.cleared { 520.0 } else { 360.0 };
            m.vel = m.vel.lerp(d.normalize_or_zero() * pull, (10.0 * dt).min(1.0));
        } else {
            m.vel *= (1.0 - 5.0 * dt).max(0.0);
        }
        pos += m.vel * dt;
        pos.x = pos.x.clamp(-arena.half.x + 6.0, arena.half.x - 6.0);
        pos.y = pos.y.clamp(-arena.half.y + 10.0, arena.half.y - 4.0);
        tf.translation.x = pos.x;
        tf.translation.y = pos.y + (clock.t * 6.0 + pos.x).sin() * 0.25;

        if dist < 16.0 && m.age > 0.15 {
            match *pickup {
                Pickup::Soul(v) => {
                    run.souls += v;
                    sfx.play(Sound::Soul, 0.35);
                    fx::burst(&mut commands, &mut rng, pos, Color::srgb(0.6, 0.9, 1.0), 2, 60.0);
                }
                Pickup::Heal(v) => {
                    p.hp = (p.hp + v).min(stats.max_hp);
                    sfx.play(Sound::Heal, 0.7);
                    fx::damage_number(&mut commands, &mut rng, target + Vec2::new(0.0, 30.0), format!("+{v:.0}"), Color::srgb(0.5, 1.0, 0.6), false);
                }
            }
            commands.entity(e).despawn();
        }
    }
}

pub fn portal_system(
    clock: Res<Clock>,
    mut run: ResMut<Run>,
    players: Query<(&Transform, &Player)>,
    mut portals: Query<(&mut Transform, &mut Sprite), (With<Portal>, Without<Player>)>,
) {
    let Some((pt, p)) = players.iter().next() else { return };
    for (mut tf, mut sprite) in portals.iter_mut() {
        // Tear open, then breathe.
        let open = (tf.scale.y + clock.dt * 3.0).min(1.0);
        tf.scale = Vec3::new(open * (1.0 + (clock.t * 5.0).sin() * 0.06), open, 1.0);
        sprite.color.set_alpha(open);
        let d = pt.translation.truncate().distance(tf.translation.truncate());
        if open >= 1.0 && d < 22.0 && !p.dead && !run.leaving {
            run.leaving = true;
            run.fade_target = 1.0;
        }
    }
}
