//! HUD, boss bar, banners, fade overlay and the full-screen menus.

use bevy::prelude::*;

use crate::assets::GameAssets;
use crate::config::cfg;
use crate::enemy::Enemy;
use crate::game::{stacks, Phase, PlayerStats, Run, Upgrade};
use crate::player::Player;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Hud {
    Root,
    HpFill,
    HpText,
    ReiFill,
    GaugeFill,
    GaugeLabel,
    Form,
    Stats,
    Dash(u32),
    BossRoot,
    BossFill,
    BossName,
    BannerBand,
    BannerTitle,
    BannerSub,
    Hint,
    FadeOverlay,
}

#[derive(Component)]
pub struct MenuRoot;

/// Set by clicking an upgrade card; consumed by the input system.
#[derive(Resource, Default)]
pub struct CardClick(pub Option<usize>);

fn font(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

const PANEL: Color = Color::srgba(0.03, 0.04, 0.08, 0.82);
const EDGE: Color = Color::srgba(0.45, 0.55, 0.75, 0.55);

fn bar(parent: &mut ChildSpawnerCommands, width: f32, height: f32, color: Color, fill: Hud) {
    parent
        .spawn((
            Node {
                width: Val::Px(width),
                height: Val::Px(height),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.04, 0.9)),
            BorderColor::all(EDGE),
        ))
        .with_children(|slot| {
            slot.spawn((fill, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(color)));
        });
}

pub fn spawn_ui(commands: &mut Commands) {
    // --- Top-left status ---------------------------------------------------
    commands
        .spawn((
            Hud::Root,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(14.0),
                left: Val::Px(14.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(EDGE),
        ))
        .with_children(|root| {
            root.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                bar(row, 230.0, 14.0, Color::srgb(0.86, 0.2, 0.22), Hud::HpFill);
                row.spawn((Hud::HpText, Text::new("100/100"), font(12.0), TextColor(Color::srgb(0.95, 0.9, 0.9))));
            });
            bar(root, 190.0, 8.0, Color::srgb(0.2, 0.62, 0.98), Hud::ReiFill);
            root.spawn(Node { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() }).with_children(|row| {
                bar(row, 190.0, 6.0, Color::srgb(0.95, 0.75, 0.15), Hud::GaugeFill);
                row.spawn((Hud::GaugeLabel, Text::new(""), font(11.0), TextColor(Color::srgb(1.0, 0.35, 0.35))));
            });
            root.spawn(Node { column_gap: Val::Px(5.0), align_items: AlignItems::Center, margin: UiRect::top(Val::Px(2.0)), ..default() })
                .with_children(|row| {
                    for i in 0..3 {
                        row.spawn((
                            Hud::Dash(i),
                            Node { width: Val::Px(16.0), height: Val::Px(5.0), ..default() },
                            BackgroundColor(Color::srgb(0.8, 0.9, 1.0)),
                        ));
                    }
                    row.spawn((Hud::Form, Text::new("SHIKAI"), font(11.0), TextColor(Color::srgb(0.45, 0.8, 1.0)), Node {
                        margin: UiRect::left(Val::Px(8.0)),
                        ..default()
                    }));
                });
            root.spawn((Hud::Stats, Text::new(""), font(12.0), TextColor(Color::srgb(0.82, 0.88, 0.96))));
        });

    // --- Boss bar ------------------------------------------------------------
    commands
        .spawn((
            Hud::BossRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(18.0),
                left: Val::Percent(50.0),
                margin: UiRect::left(Val::Px(-242.0)),
                width: Val::Px(484.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((Hud::BossName, Text::new(""), font(15.0), TextColor(Color::srgb(1.0, 0.86, 0.86))));
            bar(root, 460.0, 12.0, Color::srgb(0.8, 0.12, 0.2), Hud::BossFill);
        });

    // --- Centre banner -------------------------------------------------------
    commands
        .spawn((
            Hud::BannerBand,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Percent(20.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                padding: UiRect::vertical(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|root| {
            root.spawn((Hud::BannerTitle, Text::new(""), font(44.0), TextColor(Color::WHITE)));
            root.spawn((Hud::BannerSub, Text::new(""), font(16.0), TextColor(Color::WHITE)));
        });

    // --- Controls hint -------------------------------------------------------
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|root| {
            root.spawn((
                Hud::Hint,
                Node { padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)), ..default() },
                BackgroundColor(PANEL),
                Text::new("WASD move   |   LMB / J slash   |   RMB / K Getsuga   |   SPACE Shunpo   |   Q Hollow mask   |   ESC pause"),
                font(12.5),
                TextColor(Color::srgb(0.9, 0.94, 1.0)),
            ));
        });

    // --- Fade overlay & menu layer -------------------------------------------
    commands.spawn((
        Hud::FadeOverlay,
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
        GlobalZIndex(50),
    ));
    commands.spawn((
        MenuRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(14.0),
            ..default()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(100),
    ));
}

fn set_text(text: &mut Mut<Text>, s: &str) {
    if text.0 != s {
        text.0 = s.to_string();
    }
}

pub fn hud_system(
    run: Res<Run>,
    stats: Res<PlayerStats>,
    players: Query<&Player>,
    enemies: Query<&Enemy>,
    mut items: Query<(
        &Hud,
        Option<&mut Node>,
        Option<&mut Text>,
        Option<&mut BackgroundColor>,
        Option<&mut TextColor>,
        Option<&mut Visibility>,
    )>,
) {
    let Some(p) = players.iter().next() else { return };
    let boss = enemies.iter().find(|e| e.is_boss() && e.alive());
    let in_run = !matches!(run.phase, Phase::Title);
    let (banner_alpha, banner) = match &run.banner {
        Some(b) => {
            let a = (b.t / 0.25).min(1.0) * ((b.dur - b.t) / 0.5).clamp(0.0, 1.0);
            (a, Some(b))
        }
        None => (0.0, None),
    };

    for (item, node, text, bg, color, vis) in items.iter_mut() {
        match *item {
            Hud::Root => {
                if let Some(mut v) = vis {
                    *v = if in_run { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
            Hud::HpFill => {
                if let Some(mut n) = node {
                    n.width = Val::Percent((p.hp / stats.max_hp * 100.0).clamp(0.0, 100.0));
                }
            }
            Hud::HpText => {
                if let Some(mut t) = text {
                    set_text(&mut t, &format!("{:.0}/{:.0}", p.hp.ceil().max(0.0), stats.max_hp));
                }
            }
            Hud::ReiFill => {
                if let Some(mut n) = node {
                    n.width = Val::Percent((p.rei / stats.max_rei * 100.0).clamp(0.0, 100.0));
                }
                if let Some(mut b) = bg {
                    let ready = p.rei >= cfg().player.getsuga_cost || p.masked();
                    b.0 = if ready { Color::srgb(0.2, 0.62, 0.98) } else { Color::srgb(0.16, 0.3, 0.5) };
                }
            }
            Hud::GaugeFill => {
                if let Some(mut n) = node {
                    n.width = Val::Percent(p.gauge.clamp(0.0, 100.0));
                }
                if let Some(mut b) = bg {
                    b.0 = if p.masked() || p.gauge >= 100.0 { Color::srgb(1.0, 0.2, 0.25) } else { Color::srgb(0.95, 0.75, 0.15) };
                }
            }
            Hud::GaugeLabel => {
                if let Some(mut t) = text {
                    let s = if p.masked() {
                        "HOLLOW"
                    } else if p.gauge >= 100.0 {
                        "MASK READY [Q]"
                    } else {
                        ""
                    };
                    set_text(&mut t, s);
                }
            }
            Hud::Form => {
                if let (Some(mut t), Some(mut c)) = (text, color) {
                    let (s, col) = if p.masked() {
                        ("HOLLOWFIED", Color::srgb(1.0, 0.25, 0.3))
                    } else if stats.bankai {
                        ("BANKAI", Color::srgb(1.0, 0.5, 0.2))
                    } else {
                        ("SHIKAI", Color::srgb(0.45, 0.8, 1.0))
                    };
                    set_text(&mut t, s);
                    c.0 = col;
                }
            }
            Hud::Stats => {
                if let Some(mut t) = text {
                    let secs = run.time as u32;
                    set_text(
                        &mut t,
                        &format!("DEPTH {}   SOULS {}   KILLS {}   {}:{:02}", run.depth, run.souls, run.kills, secs / 60, secs % 60),
                    );
                }
            }
            Hud::Dash(i) => {
                if let Some(mut b) = bg {
                    b.0 = if i >= stats.dash_charges {
                        Color::NONE
                    } else if i < p.dash_ready {
                        Color::srgb(0.8, 0.92, 1.0)
                    } else {
                        Color::srgba(0.3, 0.36, 0.45, 0.9)
                    };
                }
            }
            Hud::BossRoot => {
                if let Some(mut v) = vis {
                    *v = if boss.is_some() && run.phase != Phase::Title { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
            Hud::BossFill => {
                if let (Some(mut n), Some(b)) = (node, boss) {
                    n.width = Val::Percent((b.hp / b.max_hp * 100.0).clamp(0.0, 100.0));
                }
            }
            Hud::BossName => {
                if let (Some(mut t), Some(b)) = (text, boss) {
                    set_text(&mut t, b.kind.boss_name());
                }
            }
            Hud::BannerBand => {
                if let Some(mut b) = bg {
                    b.0 = Color::srgba(0.0, 0.0, 0.03, 0.6 * banner_alpha);
                }
            }
            Hud::BannerTitle => {
                if let (Some(mut t), Some(mut c)) = (text, color) {
                    set_text(&mut t, banner.map(|b| b.title.as_str()).unwrap_or(""));
                    let col = banner.map(|b| b.color).unwrap_or(Color::WHITE);
                    c.0 = col.with_alpha(banner_alpha);
                }
            }
            Hud::BannerSub => {
                if let (Some(mut t), Some(mut c)) = (text, color) {
                    set_text(&mut t, banner.map(|b| b.sub.as_str()).unwrap_or(""));
                    c.0 = Color::srgba(0.9, 0.93, 1.0, banner_alpha);
                }
            }
            Hud::Hint => {
                if let Some(mut v) = vis {
                    let show = run.phase == Phase::Playing && run.depth <= 1;
                    *v = if show { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
            Hud::FadeOverlay => {
                if let Some(mut b) = bg {
                    b.0 = Color::srgba(0.0, 0.0, 0.0, run.fade);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Menus
// ---------------------------------------------------------------------------

fn label(p: &mut ChildSpawnerCommands, s: impl Into<String>, size: f32, color: Color) {
    p.spawn((Text::new(s), font(size), TextColor(color), TextLayout::justify(Justify::Center)));
}

fn run_summary(run: &Run) -> String {
    let secs = run.time as u32;
    format!(
        "Depth {}   |   {} kills   |   {} souls   |   {}:{:02}   |   best depth {}",
        run.depth,
        run.kills,
        run.souls,
        secs / 60,
        secs % 60,
        run.best_depth.max(run.depth)
    )
}

fn upgrade_summary(run: &Run) -> String {
    let mut seen: Vec<Upgrade> = Vec::new();
    for &u in &run.taken {
        if !seen.contains(&u) {
            seen.push(u);
        }
    }
    if seen.is_empty() {
        return "No upgrades yet".into();
    }
    seen.iter()
        .map(|&u| {
            let n = stacks(&run.taken, u);
            if n > 1 { format!("{} x{}", u.info().name, n) } else { u.info().name.to_string() }
        })
        .collect::<Vec<_>>()
        .join("   |   ")
}

const DIM: Color = Color::srgb(0.7, 0.76, 0.86);
const BRIGHT: Color = Color::srgb(0.93, 0.95, 1.0);

fn build_title(p: &mut ChildSpawnerCommands, assets: &GameAssets, run: &Run) {
    p.spawn((ImageNode::new(assets.moon.clone()), Node { width: Val::Px(128.0), height: Val::Px(128.0), ..default() }));
    label(p, "HOLLOWFIED", 72.0, Color::srgb(0.95, 0.96, 1.0));
    label(p, "Descend through Hueco Mundo. Die. Descend again.", 18.0, DIM);
    p.spawn(Node { height: Val::Px(10.0), ..default() });
    label(
        p,
        "WASD  move        LMB / J  slash (hold for a 3-hit combo)        RMB / K  Getsuga Tensho\nSPACE / SHIFT  Shunpo (invulnerable)        Q  Hollow mask when the gauge is full        ESC  pause",
        14.0,
        DIM,
    );
    p.spawn(Node { height: Val::Px(10.0), ..default() });
    label(p, "Press ENTER to descend", 24.0, Color::srgb(1.0, 0.82, 0.35));
    if run.best_depth > 0 {
        label(p, format!("Deepest run: depth {}", run.best_depth), 14.0, DIM);
    }
}

fn build_upgrade(p: &mut ChildSpawnerCommands, run: &Run, hp: f32, max_hp: f32) {
    label(p, format!("DEPTH {} CLEARED", run.depth), 16.0, DIM);
    label(p, "CHOOSE A POWER", 40.0, BRIGHT);
    p.spawn(Node { column_gap: Val::Px(22.0), margin: UiRect::vertical(Val::Px(12.0)), ..default() }).with_children(|row| {
        for (i, &u) in run.offers.iter().enumerate() {
            let info = u.info();
            let owned = stacks(&run.taken, u);
            let rim = info.rarity.color();
            let mut card = row.spawn((
                Node {
                    width: Val::Px(270.0),
                    height: Val::Px(250.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(18.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.07, 0.09, 0.15, 0.97)),
                BorderColor::all(rim.with_alpha(0.7)),
            ));
            let id = card.id();
            card.with_children(|c| {
                label(c, format!("[ {} ]", i + 1), 20.0, Color::srgb(1.0, 0.82, 0.35));
                label(c, info.rarity.label(), 12.0, rim);
                label(c, info.name, 24.0, BRIGHT);
                label(c, info.desc, 15.0, DIM);
                if owned > 0 {
                    label(c, format!("owned x{owned}"), 12.0, Color::srgb(0.55, 0.62, 0.72));
                }
            });
            card.observe(move |_: On<PointerClick>, mut click: ResMut<CardClick>| {
                click.0 = Some(i);
            });
            card.observe(move |_: On<PointerOver>, mut q: Query<(&mut BorderColor, &mut BackgroundColor)>| {
                if let Ok((mut b, mut bg)) = q.get_mut(id) {
                    *b = BorderColor::all(rim);
                    bg.0 = Color::srgba(0.11, 0.14, 0.22, 0.98);
                }
            });
            card.observe(move |_: On<PointerOut>, mut q: Query<(&mut BorderColor, &mut BackgroundColor)>| {
                if let Ok((mut b, mut bg)) = q.get_mut(id) {
                    *b = BorderColor::all(rim.with_alpha(0.7));
                    bg.0 = Color::srgba(0.07, 0.09, 0.15, 0.97);
                }
            });
        }
    });
    let reroll = if run.souls >= run.reroll_cost {
        format!("[R] reroll for {} souls   |   you have {}", run.reroll_cost, run.souls)
    } else {
        format!("Reroll costs {} souls   |   you have {}", run.reroll_cost, run.souls)
    };
    let heal = if hp >= max_hp {
        format!("HP {:.0}/{:.0}", hp.ceil(), max_hp)
    } else {
        format!("HP {:.0}/{:.0}   |   [H] restore 35% for {} souls", hp.ceil(), max_hp, run.heal_cost)
    };
    label(p, "Press 1 / 2 / 3 or click a card", 15.0, BRIGHT);
    label(p, reroll, 13.0, DIM);
    label(p, heal, 13.0, Color::srgb(0.55, 0.95, 0.65));
}

fn build_menu(p: &mut ChildSpawnerCommands, assets: &GameAssets, run: &Run, hp: f32, max_hp: f32) {
    match run.phase {
        Phase::Playing => {}
        Phase::Title => build_title(p, assets, run),
        Phase::Upgrade => build_upgrade(p, run, hp, max_hp),
        Phase::Paused => {
            label(p, "PAUSED", 48.0, BRIGHT);
            label(p, run_summary(run), 15.0, DIM);
            p.spawn(Node { max_width: Val::Px(900.0), ..default() }).with_children(|c| {
                label(c, upgrade_summary(run), 14.0, Color::srgb(0.6, 0.8, 1.0));
            });
            label(p, "ESC resume   |   R abandon run and restart", 15.0, Color::srgb(1.0, 0.82, 0.35));
        }
        Phase::Dead => {
            label(p, "YOU FELL", 64.0, Color::srgb(0.95, 0.2, 0.22));
            label(p, run_summary(run), 16.0, BRIGHT);
            p.spawn(Node { max_width: Val::Px(900.0), ..default() }).with_children(|c| {
                label(c, upgrade_summary(run), 13.0, DIM);
            });
            label(p, "Press ENTER to descend again", 22.0, Color::srgb(1.0, 0.82, 0.35));
        }
        Phase::Victory => {
            label(p, "LAS NOCHES HAS FALLEN", 52.0, Color::srgb(1.0, 0.85, 0.35));
            label(p, run_summary(run), 16.0, BRIGHT);
            p.spawn(Node { max_width: Val::Px(900.0), ..default() }).with_children(|c| {
                label(c, upgrade_summary(run), 13.0, DIM);
            });
            label(p, "ENTER keep descending (endless)   |   R start a new run", 20.0, BRIGHT);
        }
    }
}

/// Rebuilds the menu layer whenever the phase (or what an upgrade screen shows) changes.
pub fn menu_system(
    mut commands: Commands,
    assets: Res<GameAssets>,
    run: Res<Run>,
    stats: Res<PlayerStats>,
    players: Query<&Player>,
    mut last: Local<Option<(Phase, u32, usize, u32)>>,
    mut roots: Query<(Entity, &mut BackgroundColor), With<MenuRoot>>,
) {
    let hp = players.iter().next().map(|p| p.hp).unwrap_or(0.0);
    // Anything the upgrade screen prints (souls, costs) is folded into the key so it stays current.
    let shown = if run.phase == Phase::Upgrade { run.souls + run.reroll_cost * 7 + run.heal_cost * 13 } else { 0 };
    let key = (run.phase, shown, run.offers.len(), hp as u32);
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    let Some((root, mut bg)) = roots.iter_mut().next() else { return };
    bg.0 = match run.phase {
        Phase::Title => Color::srgb(0.02, 0.025, 0.05),
        Phase::Paused => Color::srgba(0.0, 0.0, 0.03, 0.72),
        Phase::Dead => Color::srgba(0.08, 0.0, 0.0, 0.88),
        Phase::Victory => Color::srgba(0.02, 0.02, 0.05, 0.6),
        _ => Color::NONE,
    };
    commands.entity(root).despawn_related::<Children>();
    commands.entity(root).with_children(|p| build_menu(p, &assets, &run, hp, stats.max_hp));
}
