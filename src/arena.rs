//! Procedural arenas: a walled patch of desert with a random obstacle layout per floor.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::assets::GameAssets;
use crate::fx::{FloorEntity, YSort};
use crate::game::{BossId, Floor, Run};
use crate::player::Player;
use crate::rng::Rng;

const TILE: f32 = 32.0;

pub struct Obstacle {
    pub pos: Vec2,
    pub r: f32,
    pub blocks_shots: bool,
}

#[derive(Resource, Default)]
pub struct Arena {
    /// Half extents of the walkable floor, centred on the origin.
    pub half: Vec2,
    pub obstacles: Vec<Obstacle>,
}

impl Arena {
    /// Keeps a circle inside the walls and out of every obstacle.
    pub fn resolve(&self, mut p: Vec2, r: f32) -> Vec2 {
        for _ in 0..2 {
            for o in &self.obstacles {
                let d = p - o.pos;
                let min = o.r + r;
                let len2 = d.length_squared();
                if len2 < min * min {
                    let len = len2.sqrt();
                    let n = if len > 0.001 { d / len } else { Vec2::X };
                    p = o.pos + n * min;
                }
            }
        }
        // The south wall is drawn in front of the floor, so keep feet clear of it.
        p.x = p.x.clamp(-self.half.x + r, self.half.x - r);
        p.y = p.y.clamp(-self.half.y + r + 8.0, self.half.y - 4.0);
        p
    }

    pub fn shot_blocked(&self, p: Vec2) -> bool {
        if p.x.abs() > self.half.x + 8.0 || p.y < -self.half.y - 8.0 || p.y > self.half.y + 30.0 {
            return true;
        }
        self.obstacles.iter().any(|o| o.blocks_shots && o.pos.distance_squared(p) < o.r * o.r)
    }

    fn is_free(&self, p: Vec2, r: f32) -> bool {
        p.x.abs() < self.half.x - r
            && p.y.abs() < self.half.y - r
            && self.obstacles.iter().all(|o| o.pos.distance(p) > o.r + r)
    }

    /// A random open spot at least `min_dist` from `avoid`.
    pub fn random_free(&self, rng: &mut Rng, avoid: Vec2, min_dist: f32) -> Vec2 {
        let m = 44.0;
        for attempt in 0..60 {
            let p = Vec2::new(
                rng.range(-self.half.x + m, self.half.x - m),
                rng.range(-self.half.y + m, self.half.y - m),
            );
            let need = if attempt < 40 { min_dist } else { min_dist * 0.5 };
            if p.distance(avoid) >= need && self.is_free(p, 22.0) {
                return p;
            }
        }
        Vec2::new(0.0, self.half.y * 0.5)
    }

    pub fn player_spawn(&self) -> Vec2 {
        Vec2::new(0.0, -self.half.y + 70.0)
    }
}

#[derive(Clone, Copy)]
enum Prop {
    Pillar,
    Quartz,
    Bone,
}

fn spawn_prop(commands: &mut Commands, assets: &GameAssets, arena: &mut Arena, kind: Prop, pos: Vec2, flip: bool) {
    let (image, r, blocks) = match kind {
        Prop::Pillar => (assets.pillar.clone(), 13.0, true),
        Prop::Quartz => (assets.quartz_tree.clone(), 9.0, true),
        Prop::Bone => (assets.bone.clone(), 13.0, false),
    };
    // Sprites are anchored at the feet; nudge the collider up to the middle of the base.
    arena.obstacles.push(Obstacle { pos: pos + Vec2::new(0.0, 5.0), r, blocks_shots: blocks });
    commands.spawn((
        Sprite { image, flip_x: flip, ..default() },
        Anchor::BOTTOM_CENTER,
        Transform::from_xyz(pos.x, pos.y, 10.0),
        YSort,
        FloorEntity,
    ));
}

fn can_place(arena: &Arena, p: Vec2, spacing: f32) -> bool {
    let spawn = arena.player_spawn();
    p.x.abs() < arena.half.x - 40.0
        && p.y < arena.half.y - 60.0
        && p.y > -arena.half.y + 36.0
        && p.distance(spawn) > 110.0
        && p.length() > 80.0
        && arena.obstacles.iter().all(|o| o.pos.distance(p) > spacing)
}

fn layout(commands: &mut Commands, assets: &GameAssets, arena: &mut Arena, rng: &mut Rng, boss: bool) {
    let half = arena.half;
    if boss {
        // Four pillars for cover, nothing else: boss fights need room.
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let p = Vec2::new(sx * half.x * 0.52, sy * half.y * 0.42);
            spawn_prop(commands, assets, arena, Prop::Pillar, p, false);
        }
        return;
    }

    match rng.irange(0, 3) {
        // Scatter: a loose mix of everything.
        0 => {
            let n = rng.irange(7, 12);
            for _ in 0..n {
                let kind = rng.pick(&[Prop::Pillar, Prop::Pillar, Prop::Quartz, Prop::Bone]);
                for _ in 0..12 {
                    let p = Vec2::new(rng.range(-half.x, half.x), rng.range(-half.y, half.y));
                    if can_place(arena, p, 78.0) {
                        spawn_prop(commands, assets, arena, kind, p, rng.chance(0.5));
                        break;
                    }
                }
            }
        }
        // Colonnade: a ruined grid of pillars.
        1 => {
            let step = rng.range(140.0, 180.0);
            let mut y = -half.y + step * 0.75;
            while y < half.y - 60.0 {
                let mut x = -half.x + step * 0.6;
                while x < half.x - 40.0 {
                    let p = Vec2::new(x, y);
                    if rng.chance(0.82) && can_place(arena, p, 60.0) {
                        spawn_prop(commands, assets, arena, Prop::Pillar, p, false);
                    }
                    x += step;
                }
                y += step;
            }
        }
        // Ring: pillars circling the centre.
        2 => {
            let n = rng.irange(7, 10);
            let rad = Vec2::new(half.x * 0.58, half.y * 0.55);
            let phase = rng.range(0.0, std::f32::consts::TAU);
            for i in 0..n {
                let a = phase + i as f32 / n as f32 * std::f32::consts::TAU;
                let p = Vec2::new(a.cos() * rad.x, a.sin() * rad.y);
                if can_place(arena, p, 60.0) {
                    spawn_prop(commands, assets, arena, Prop::Pillar, p, false);
                }
            }
            for _ in 0..3 {
                let p = Vec2::new(rng.range(-half.x, half.x), rng.range(-half.y, half.y));
                if can_place(arena, p, 80.0) {
                    spawn_prop(commands, assets, arena, Prop::Bone, p, rng.chance(0.5));
                }
            }
        }
        // Grove: clumps of quartz trees.
        _ => {
            let clumps = rng.irange(3, 5);
            for _ in 0..clumps {
                let c = Vec2::new(rng.range(-half.x * 0.75, half.x * 0.75), rng.range(-half.y * 0.7, half.y * 0.7));
                let n = rng.irange(3, 5);
                for _ in 0..n {
                    let p = c + rng.dir() * rng.range(20.0, 80.0);
                    if can_place(arena, p, 46.0) {
                        spawn_prop(commands, assets, arena, Prop::Quartz, p, rng.chance(0.5));
                    }
                }
            }
        }
    }
}

fn spawn_ground(commands: &mut Commands, assets: &GameAssets, arena: &Arena, rng: &mut Rng) {
    let half = arena.half;
    let tiles_x = (half.x * 2.0 / TILE).round() as i32;
    let tiles_y = (half.y * 2.0 / TILE).round() as i32;

    // Dark dunes stretching away beyond the walls.
    let outer = Vec2::new(half.x * 2.0 + TILE * 44.0, half.y * 2.0 + TILE * 36.0);
    commands.spawn((
        Sprite {
            image: assets.sand.clone(),
            color: Color::srgb(0.26, 0.29, 0.40),
            custom_size: Some(outer),
            image_mode: SpriteImageMode::Tiled { tile_x: true, tile_y: true, stretch_value: 1.0 },
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, -0.5),
        FloorEntity,
    ));

    // Moonlit floor inside.
    for tx in 0..tiles_x {
        for ty in 0..tiles_y {
            let x = -half.x + (tx as f32 + 0.5) * TILE;
            let y = -half.y + (ty as f32 + 0.5) * TILE;
            let h = rng.next_u32();
            let shade = match h % 7 {
                0 => 0.87,
                1 | 2 => 0.90,
                _ => 0.93,
            };
            commands.spawn((
                Sprite {
                    image: assets.sand.clone(),
                    color: Color::srgb(shade * 0.90, shade * 0.93, shade),
                    flip_x: h & 8 != 0,
                    flip_y: h & 16 != 0,
                    ..default()
                },
                Transform::from_xyz(x, y, 0.0),
                FloorEntity,
            ));
        }
    }

    // Walls. Each block's sprite shows its front face (lower half) and its top (upper half);
    // the block stands on the lower 32px.
    let wall = |commands: &mut Commands, x: f32, y: f32| {
        commands.spawn((
            Sprite { image: assets.wall.clone(), ..default() },
            Anchor::BOTTOM_CENTER,
            Transform::from_xyz(x, y, 10.0),
            YSort,
            FloorEntity,
        ));
    };
    for tx in -1..=tiles_x {
        let x = -half.x + (tx as f32 + 0.5) * TILE;
        wall(commands, x, half.y);
        wall(commands, x, -half.y - TILE);
    }
    for ty in 0..tiles_y {
        let y = -half.y + ty as f32 * TILE;
        wall(commands, -half.x - TILE * 0.5, y);
        wall(commands, half.x + TILE * 0.5, y);
    }

    // Scattered scrub, purely decorative.
    let scrub = (tiles_x * tiles_y) / 55;
    for _ in 0..scrub {
        let p = Vec2::new(rng.range(-half.x + 20.0, half.x - 20.0), rng.range(-half.y + 30.0, half.y - 20.0));
        commands.spawn((
            Sprite { image: assets.bush.clone(), flip_x: rng.chance(0.5), color: Color::srgba(1.0, 1.0, 1.0, 0.9), ..default() },
            Anchor::BOTTOM_CENTER,
            Transform::from_xyz(p.x, p.y, 10.0),
            YSort,
            FloorEntity,
        ));
    }
}

fn boss_title(b: BossId) -> (&'static str, &'static str) {
    match b {
        BossId::Tosen => ("KANAME TOSEN", "The blind blade"),
        BossId::Gin => ("GIN ICHIMARU", "Thirteen kilometres of steel"),
        BossId::Grimmjow => ("GRIMMJOW", "The sixth fang"),
        BossId::Ulquiorra => ("ULQUIORRA", "Emptiness itself"),
        BossId::Aizen => ("SOSUKE AIZEN", "Lord of Las Noches"),
    }
}

/// Wipes the previous floor and builds the next one whenever `run.build_request` is set.
pub fn build_floor_system(
    mut commands: Commands,
    assets: Res<GameAssets>,
    mut run: ResMut<Run>,
    mut arena: ResMut<Arena>,
    mut rng: ResMut<Rng>,
    old: Query<Entity, With<FloorEntity>>,
    mut players: Query<(&mut Transform, &mut Player)>,
) {
    if !run.build_request {
        return;
    }
    run.build_request = false;

    for e in old.iter() {
        commands.entity(e).despawn();
    }

    let depth = run.depth;
    let boss = Run::boss_for_depth(depth);

    let (tx, ty) = if boss.is_some() {
        (30, 20)
    } else {
        let grow = (depth as i32 / 3).min(4);
        (rng.irange(24, 28 + grow) + grow, rng.irange(16, 19 + grow))
    };
    arena.half = Vec2::new(tx as f32 * TILE * 0.5, ty as f32 * TILE * 0.5);
    arena.obstacles.clear();

    spawn_ground(&mut commands, &assets, &arena, &mut rng);
    layout(&mut commands, &assets, &mut arena, &mut rng, boss.is_some());

    let waves = if boss.is_some() { 0 } else if depth <= 2 { 2 } else { 3 };
    run.floor = Floor { waves_left: waves, wave_timer: 1.0, boss, ..default() };

    match boss {
        Some(b) => {
            let (name, sub) = boss_title(b);
            run.show_banner(name, sub, 2.6, Color::srgb(1.0, 0.35, 0.35));
        }
        None => {
            let sub = if depth == 1 { "Clear the hollows. Find the way down." } else { "" };
            run.show_banner(format!("DEPTH {depth}"), sub, 2.0, Color::srgb(0.9, 0.94, 1.0));
        }
    }

    if let Some((mut tf, mut p)) = players.iter_mut().next() {
        let s = arena.player_spawn();
        tf.translation.x = s.x;
        tf.translation.y = s.y;
        p.on_new_floor();
    }
    run.snap_camera = true;
}
