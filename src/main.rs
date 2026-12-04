//! BLEACH: Hollowfied — a 3/4 top-down roguelike set in Hueco Mundo.
//!
//! A run is a descent through procedurally laid-out arenas. Clear the waves, step through the
//! Garganta, pick one of three upgrades, go deeper. Every third depth is a boss. Death ends the run.

mod arena;
mod assets;
mod combat;
mod config;
mod dev;
mod enemy;
mod fx;
mod game;
mod player;
mod rng;
mod sfx;
mod ui;

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "BLEACH: Hollowfied - Hueco Mundo".into(),
                        resolution: (1280u32, 720u32).into(),
                        resizable: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .insert_resource(ClearColor(Color::srgb(0.02, 0.025, 0.05)))
        .insert_resource(rng::Rng::from_time())
        .insert_resource(dev::DevFlags::from_env())
        .insert_resource(game::Run { best_depth: game::load_best(), fade_target: 0.0, ..default() })
        .init_resource::<game::PlayerStats>()
        .init_resource::<game::Clock>()
        .init_resource::<game::Intent>()
        .init_resource::<arena::Arena>()
        .init_resource::<fx::ScreenShake>()
        .init_resource::<combat::DamageQueue>()
        .init_resource::<combat::PlayerHits>()
        .init_resource::<ui::CardClick>()
        .init_resource::<sfx::Sfx>()
        .add_systems(Startup, (assets::load_assets, sfx::load_sfx, setup).chain())
        .add_systems(
            Update,
            (
                game::clock_system,
                player::input_system,
                dev::bot_system,
                game::flow_system,
                arena::build_floor_system,
                (
                    player::player_system,
                    enemy::floor_system,
                    enemy::enemy_ai_system,
                    combat::player_shot_system,
                    combat::enemy_shot_system,
                    combat::apply_damage_system,
                    combat::player_damage_system,
                    combat::pickup_system,
                    combat::portal_system,
                )
                    .chain()
                    .run_if(game::playing),
                (
                    player::player_animation_system,
                    player::nel_system,
                    enemy::enemy_animation_system,
                    enemy::enemy_bar_system,
                    fx::particle_system,
                    fx::fade_system,
                    fx::damage_number_system,
                    fx::screen_shake_system,
                    fx::y_sort_system,
                    fx::camera_system,
                )
                    .chain(),
                (ui::hud_system, ui::menu_system, sfx::sfx_system, dev::dev_system),
            )
                .chain(),
        )
        .run();
}

fn setup(mut commands: Commands, assets: Res<assets::GameAssets>, stats: Res<game::PlayerStats>) {
    commands.spawn((Camera2d, fx::MainCamera, Transform::from_xyz(0.0, 0.0, 999.0)));
    player::spawn_player(&mut commands, &assets, &stats);
    ui::spawn_ui(&mut commands);
}
