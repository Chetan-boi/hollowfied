# BLEACH: Hollowfied

A 3/4 top-down action roguelike set in Hueco Mundo, built with [Bevy](https://bevyengine.org).
Unofficial, non-commercial fan project.

Descend through procedurally laid-out arenas, cut down hollows, pick one of three upgrades after
every floor, and fight a boss every third depth. Die and the run is over.

![Ichigo surrounded by a pack of hollows at depth 10](docs/swarm.png)

| | |
|---|---|
| ![Gin Ichimaru boss intro](docs/boss-gin.png) | ![Dodging a ring of projectiles](docs/bullet-ring.png) |
| ![Fighting hollows among dead trees](docs/combat.png) | ![Choosing an upgrade between floors](docs/upgrades.png) |

## Run

```bash
cargo run
```

The first build optimises Bevy and takes several minutes; later builds take seconds.

## Play

- **WASD** move, **Space/Shift** Shunpo (invulnerable dash)
- **Left mouse / J** slash (3-hit combo, refills Reiatsu)
- **Right mouse / K** Getsuga Tensho (ranged, costs Reiatsu)
- **Q** Hollow mask when the gauge is full

Full controls and tips: [keymap.md](keymap.md).

## Tuning

Player stats, enemy stats and the difficulty curve are in [config.toml](config.toml). Edit and restart.

## Code map

| File | What it holds |
|------|---------------|
| `src/main.rs`   | App setup and system order |
| `src/game.rs`   | Run state, phases, upgrade pool, player stats |
| `src/arena.rs`  | Procedural arena layouts, walls, collision |
| `src/player.rs` | Input, movement, slash, Getsuga, Shunpo, mask |
| `src/enemy.rs`  | Enemy types, wave spawning, AI, boss patterns |
| `src/combat.rs` | Projectiles, damage, pickups, portal |
| `src/fx.rs`     | Screen shake, particles, damage numbers, camera |
| `src/ui.rs`     | HUD and menus |
| `src/dev.rs`    | Dev tooling: autoplay bot, god mode, screenshots (env vars, see the file header) |

## AI usage

- **Code:** written by AI, orchestrated by me.
- **Sound effects:** AI-generated.
- **Sprites:** made by me, without AI.

## Disclaimer

This is an unofficial, fan-made, non-commercial project. It is not affiliated with, endorsed by or
sponsored by Tite Kubo, Shueisha, Studio Pierrot or any other producer or rights holder of the
*Bleach* manga and anime. *Bleach* and its characters belong to their respective owners.
