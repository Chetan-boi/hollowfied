# BLEACH: Hollowfied — Keymap

Keybindings live in `input_system` in `src/player.rs`.

## Movement
| Key(s)                   | Action                                             |
|--------------------------|----------------------------------------------------|
| W A S D / Arrow keys     | Move                                               |
| Space / Shift            | Shunpo — dash in your move direction, invulnerable |

## Combat
| Key(s)            | Action                                                                 |
|-------------------|------------------------------------------------------------------------|
| Left mouse / J    | Slash. Hold to chain a 3-hit combo; the third swing hits harder, wider |
| Right mouse / K   | Getsuga Tensho — ranged crescent, costs 30 Reiatsu                     |
| Q / E / F         | Hollow mask, once the yellow gauge is full                             |

Mouse attacks aim at the cursor. Keyboard attacks (J / K) auto-aim at the nearest enemy, so the
game is fully playable on keyboard alone.

## Menus
| Key(s)            | Action                                   |
|-------------------|------------------------------------------|
| Enter             | Start / retry / continue                 |
| 1 / 2 / 3 or click| Pick an upgrade                          |
| R                 | Reroll upgrades (costs souls) / restart from the pause, death and victory screens |
| H                 | On the upgrade screen: spend souls to restore 35% HP |
| Esc / P           | Pause                                    |

## How a run works
- Each **depth** is a walled arena with a random layout. Clear every wave and a Garganta opens.
- Step through it and choose **one of three upgrades**. Then go deeper.
- Every **third depth is a boss**: Tosen, Gin, Grimmjow, Ulquiorra, Aizen. Beating Tosen unlocks
  **Bankai** for the rest of the run. Beating Aizen on depth 15 wins; you can keep going endlessly.
- **Death ends the run.** Only your deepest depth is remembered.

## Tips
- Slashes are free and **refill Reiatsu**; spend it on Getsuga for anything you don't want to stand next to.
- Enemies flash and draw a red line before they lunge. Shunpo sideways, then punish while they recover.
- Pillars and quartz trees block shots, yours and theirs.
- Putting on the mask blasts nearby enemies back and erases bullets around you. It is also a panic button.
- Souls buy rerolls and heals between floors, so spend them.
