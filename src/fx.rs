//! Juice: screen shake, particles, fading sprites, damage numbers, depth sorting and the camera.

use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::arena::Arena;
use crate::assets::GameAssets;
use crate::config::cfg;
use crate::game::{Clock, Intent, Run};
use crate::player::Player;
use crate::rng::Rng;

#[derive(Component)]
pub struct MainCamera;

/// Everything that belongs to the current floor and is wiped when the next one is built.
#[derive(Component)]
pub struct FloorEntity;

/// Sprites sorted by their feet: lower on screen draws in front.
#[derive(Component)]
pub struct YSort;

pub fn y_sort_system(mut q: Query<&mut Transform, With<YSort>>) {
    for mut t in q.iter_mut() {
        t.translation.z = 10.0 - t.translation.y * 0.001;
    }
}

pub fn z_for(y: f32) -> f32 {
    10.0 - y * 0.001
}

// ---------------------------------------------------------------------------
// Screen shake
// ---------------------------------------------------------------------------

#[derive(Resource, Default)]
pub struct ScreenShake {
    pub trauma: f32,
    pub offset: Vec2,
    pub rotation: f32,
    time_acc: f32,
}

impl ScreenShake {
    pub fn add(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).min(1.0);
    }
}

pub fn screen_shake_system(clock: Res<Clock>, mut shake: ResMut<ScreenShake>) {
    let f = &cfg().feel;
    let dt = clock.raw_dt;
    shake.trauma = (shake.trauma - f.shake_decay_rate * dt).max(0.0);
    shake.time_acc += dt;
    let k = shake.trauma * shake.trauma;
    let t = shake.time_acc;
    shake.offset = Vec2::new((t * 61.1).sin(), (t * 73.7).sin()) * f.shake_max_offset_px * k;
    shake.rotation = (t * 47.3).sin() * f.shake_max_rot_rad * k;
}

pub fn camera_system(
    clock: Res<Clock>,
    shake: Res<ScreenShake>,
    arena: Res<Arena>,
    intent: Res<Intent>,
    mut run: ResMut<Run>,
    mut base: Local<Vec2>,
    windows: Query<&Window>,
    players: Query<&Transform, (With<Player>, Without<MainCamera>)>,
    mut cams: Query<&mut Transform, With<MainCamera>>,
) {
    let Some(pt) = players.iter().next() else { return };
    let Some(mut ct) = cams.iter_mut().next() else { return };
    let zoom = cfg().game.zoom.max(0.25);
    ct.scale = Vec3::new(1.0 / zoom, 1.0 / zoom, 1.0);

    let player = pt.translation.truncate() + Vec2::new(0.0, 20.0);
    // Lean a little toward the cursor so you can see what you're aiming at.
    let lead = intent.cursor.map(|c| (c - player).clamp_length_max(220.0) * 0.14).unwrap_or(Vec2::ZERO);
    let mut target = player + lead;

    // Keep the view inside the arena (plus a margin of desert) when the arena is bigger than the screen.
    if let Some(w) = windows.iter().next() {
        let view = Vec2::new(w.width(), w.height()) / zoom * 0.5;
        let lim = (arena.half + Vec2::splat(110.0) - view).max(Vec2::ZERO);
        target = target.clamp(-lim, lim);
    }

    // `base` is the smoothed follow position; shake is layered on top so it never feeds back.
    if run.snap_camera {
        run.snap_camera = false;
        *base = target;
    } else {
        let k = (8.0 * clock.raw_dt).clamp(0.0, 1.0);
        *base = base.lerp(target, k);
    }
    ct.translation.x = base.x + shake.offset.x;
    ct.translation.y = base.y + shake.offset.y;
    ct.rotation = Quat::from_rotation_z(shake.rotation);
}

// ---------------------------------------------------------------------------
// Fading sprites
// ---------------------------------------------------------------------------

/// Fades the sprite out over `life` seconds, optionally growing it, then despawns.
#[derive(Component)]
pub struct Fade {
    pub t: f32,
    pub life: f32,
    pub alpha: f32,
    /// Scale multiplier gained per second.
    pub grow: f32,
    /// Runs on real time (keeps animating during hit-stop / menus).
    pub realtime: bool,
}

impl Fade {
    pub fn new(life: f32, alpha: f32) -> Self {
        Self { t: 0.0, life, alpha, grow: 0.0, realtime: false }
    }

    pub fn grow(mut self, per_sec: f32) -> Self {
        self.grow = per_sec;
        self
    }
}

pub fn fade_system(
    mut commands: Commands,
    clock: Res<Clock>,
    mut q: Query<(Entity, &mut Fade, &mut Sprite, &mut Transform)>,
) {
    for (e, mut f, mut sprite, mut tf) in q.iter_mut() {
        let dt = if f.realtime { clock.raw_dt } else { clock.dt };
        f.t += dt;
        let k = (1.0 - f.t / f.life).clamp(0.0, 1.0);
        sprite.color.set_alpha(f.alpha * k);
        if f.grow != 0.0 {
            let s = 1.0 + f.grow * dt;
            tf.scale.x *= s;
            tf.scale.y *= s;
        }
        if f.t >= f.life {
            commands.entity(e).despawn();
        }
    }
}

// ---------------------------------------------------------------------------
// Particles
// ---------------------------------------------------------------------------

#[derive(Component)]
pub struct Particle {
    pub vel: Vec2,
    pub t: f32,
    pub life: f32,
    pub drag: f32,
}

pub fn particle_system(
    mut commands: Commands,
    clock: Res<Clock>,
    mut q: Query<(Entity, &mut Particle, &mut Sprite, &mut Transform)>,
) {
    let dt = clock.dt;
    for (e, mut p, mut sprite, mut tf) in q.iter_mut() {
        p.t += dt;
        let v = p.vel;
        tf.translation.x += v.x * dt;
        tf.translation.y += v.y * dt;
        let drag = (1.0 - p.drag * dt).max(0.0);
        p.vel *= drag;
        let k = (1.0 - p.t / p.life).clamp(0.0, 1.0);
        sprite.color.set_alpha(k);
        if p.t >= p.life {
            commands.entity(e).despawn();
        }
    }
}

pub fn burst(commands: &mut Commands, rng: &mut Rng, pos: Vec2, color: Color, count: u32, speed: f32) {
    for _ in 0..count {
        let size = rng.range(2.0, 4.5);
        commands.spawn((
            Particle { vel: rng.dir() * rng.range(speed * 0.3, speed), t: 0.0, life: rng.range(0.25, 0.6), drag: 3.5 },
            Sprite { color, custom_size: Some(Vec2::splat(size)), ..default() },
            Transform::from_xyz(pos.x, pos.y, 20.0),
            FloorEntity,
        ));
    }
}

// ---------------------------------------------------------------------------
// One-shot effects
// ---------------------------------------------------------------------------

pub fn hit_spark(commands: &mut Commands, assets: &GameAssets, pos: Vec2, color: Color, scale: f32) {
    commands.spawn((
        Sprite { image: assets.hit_spark.clone(), color, ..default() },
        Transform::from_xyz(pos.x, pos.y, 21.0).with_scale(Vec3::splat(scale)),
        Fade::new(0.16, 1.0).grow(2.5),
        FloorEntity,
    ));
}

pub fn flash_step(commands: &mut Commands, assets: &GameAssets, pos: Vec2, color: Color) {
    commands.spawn((
        Sprite { image: assets.shunpo.clone(), color, ..default() },
        Transform::from_xyz(pos.x, pos.y + 24.0, z_for(pos.y) - 0.01),
        Fade::new(0.24, 0.75),
        FloorEntity,
    ));
}

/// Expanding ground ring (shockwaves, explosions, warnings).
pub fn ground_ring(commands: &mut Commands, assets: &GameAssets, pos: Vec2, color: Color, radius: f32, life: f32) {
    let start = (radius / 24.0) * 0.35;
    commands.spawn((
        Sprite { image: assets.ring.clone(), color, ..default() },
        Transform::from_xyz(pos.x, pos.y, 1.5).with_scale(Vec3::new(start, start, 1.0)),
        Fade::new(life, color.alpha()).grow(1.9 / life),
        FloorEntity,
    ));
}

/// A thin warning line from `from` along `dir`.
pub fn warn_line(commands: &mut Commands, from: Vec2, dir: Vec2, len: f32, life: f32, color: Color) {
    commands.spawn((
        Sprite { color, custom_size: Some(Vec2::new(len, 2.0)), ..default() },
        Anchor::CENTER_LEFT,
        Transform::from_xyz(from.x, from.y, 19.0).with_rotation(Quat::from_rotation_z(dir.to_angle())),
        Fade::new(life, color.alpha()),
        FloorEntity,
    ));
}

#[derive(Component)]
pub struct DamageNumber {
    pub t: f32,
    pub vel: Vec2,
}

pub fn damage_number(commands: &mut Commands, rng: &mut Rng, pos: Vec2, text: String, color: Color, big: bool) {
    commands.spawn((
        DamageNumber { t: 0.0, vel: Vec2::new(rng.range(-18.0, 18.0), 46.0) },
        Text2d::new(text),
        TextFont { font_size: FontSize::Px(if big { 13.0 } else { 9.0 }), ..default() },
        TextColor(color),
        Transform::from_xyz(pos.x + rng.range(-6.0, 6.0), pos.y, 30.0),
        FloorEntity,
    ));
}

pub fn damage_number_system(
    mut commands: Commands,
    clock: Res<Clock>,
    mut q: Query<(Entity, &mut DamageNumber, &mut Transform, &mut TextColor)>,
) {
    let dt = clock.raw_dt;
    for (e, mut n, mut tf, mut color) in q.iter_mut() {
        n.t += dt;
        tf.translation.x += n.vel.x * dt;
        tf.translation.y += n.vel.y * dt;
        n.vel.y -= 70.0 * dt;
        let k = (1.0 - (n.t - 0.35).max(0.0) / 0.35).clamp(0.0, 1.0);
        color.0.set_alpha(k);
        if n.t >= 0.7 {
            commands.entity(e).despawn();
        }
    }
}

/// Soft blob under a character; spawn as a child of the character.
pub fn shadow_bundle(assets: &GameAssets, width: f32) -> impl Bundle {
    (
        Sprite { image: assets.shadow.clone(), custom_size: Some(Vec2::new(width, width * 0.38)), ..default() },
        Transform::from_xyz(0.0, 1.0, -0.004),
    )
}
