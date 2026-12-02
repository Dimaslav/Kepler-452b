//! HUD «Плазменный терминал».
//!
//! Палитра — производная от `graphics::palette::ui`. Дублирована
//! локальными константами, потому что UI-палитра используется
//! и в других файлах с локальными константами — это единый
//! визуальный язык интерфейса.

use bevy::math::Rot2;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::ui::UiTransform;

use crate::combat::CombatTarget;
use crate::inventory::{Inventory, ItemKind};
use crate::player::Player;
use crate::state::GameState;
use crate::weather::WeatherInfo;
use crate::world::{WorldMap, WorldSeed};

// ==================== ПАЛИТРА ====================

const GLASS: Color = Color::srgba(0.06, 0.05, 0.03, 0.72);
const GLASS_BORDER: Color = Color::srgba(1.0, 0.75, 0.35, 0.45);
const AMBER: Color = Color::srgb(1.0, 0.76, 0.30);
const AMBER_DIM: Color = Color::srgba(1.0, 0.76, 0.30, 0.55);
const TEXT_MAIN: Color = Color::srgb(0.94, 0.92, 0.86);
const TEXT_DIM: Color = Color::srgba(0.76, 0.72, 0.66, 0.85);

const HEALTH_FILL: Color = Color::srgb(0.92, 0.32, 0.26);
const STAMINA_FILL: Color = Color::srgb(0.38, 0.86, 0.46);
const BAR_BACK: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);

const TARGET_FILL_OK: Color = Color::srgb(0.85, 0.62, 0.30);
const TARGET_FILL_LOW: Color = Color::srgb(0.92, 0.36, 0.24);

// ==================== МАРКЕРЫ ====================

#[derive(Component)]
pub(crate) struct HudRoot;

#[derive(Component)]
struct FpsText;
#[derive(Component)]
struct SeedText;
#[derive(Component)]
struct CoordsText;
#[derive(Component)]
struct BiomeText;
#[derive(Component)]
struct SpeedText;
#[derive(Component)]
struct ClockText;
#[derive(Component)]
struct WeatherText;
#[derive(Component)]
struct CompassNeedle;
#[derive(Component)]
struct HealthFill;
#[derive(Component)]
struct StaminaFill;
#[derive(Component)]
struct Crosshair;
#[derive(Component)]
struct InventoryText;

#[derive(Component)]
struct TargetHpRoot;
#[derive(Component)]
struct TargetHpFill;
#[derive(Component)]
struct TargetHpLabel;

// ==================== ХЕЛПЕРЫ UI ====================

fn corner_brackets(parent: &mut ChildSpawnerCommands) {
    const S: f32 = 10.0;
    const T: f32 = 2.0;
    for (l, t, r, b) in [
        (Some(0.0), Some(0.0), None, None),
        (None, Some(0.0), Some(0.0), None),
        (Some(0.0), None, None, Some(0.0)),
        (None, None, Some(0.0), Some(0.0)),
    ] {
        for (w, h) in [(S, T), (T, S)] {
            parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: l.map(Val::Px).unwrap_or(Val::Auto),
                    top: t.map(Val::Px).unwrap_or(Val::Auto),
                    right: r.map(Val::Px).unwrap_or(Val::Auto),
                    bottom: b.map(Val::Px).unwrap_or(Val::Auto),
                    width: Val::Px(w),
                    height: Val::Px(h),
                    ..default()
                },
                BackgroundColor(AMBER),
            ));
        }
    }
}

fn text_line(font: &Handle<Font>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(""),
        TextFont {
            font: FontSource::Handle(font.clone()),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

fn label(font: &Handle<Font>, text: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text.to_string()),
        TextFont {
            font: FontSource::Handle(font.clone()),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(color),
    )
}

fn bar_track(parent: &mut ChildSpawnerCommands, fill_marker: impl Component, fill_color: Color) {
    parent
        .spawn((
            Node {
                width: Val::Px(240.0),
                height: Val::Px(12.0),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(GLASS_BORDER),
            BackgroundColor(BAR_BACK),
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    width: Val::Percent(100.0),
                    min_width: Val::Px(0.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(fill_color),
                fill_marker,
            ));
        });
}

// ==================== SETUP ====================

pub fn setup_hud(mut commands: Commands, server: Res<AssetServer>) {
    let font = server.load("fonts/font.ttf");

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                ..default()
            },
            HudRoot,
            Visibility::Hidden,
        ))
        .with_children(|ui| {
            // ЛЕВЫЙ ВЕРХ
            ui.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(12.0),
                    left: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.0),
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
            ))
            .with_children(|p| {
                corner_brackets(p);
                p.spawn(label(&font, "◤ ТЕРМИНАЛ БОЖЕСТВА", 13.0, AMBER));
                p.spawn((text_line(&font, 15.0, TEXT_MAIN), FpsText));
                p.spawn((text_line(&font, 13.0, TEXT_DIM), SeedText));
                p.spawn((text_line(&font, 15.0, TEXT_MAIN), CoordsText));
                p.spawn((text_line(&font, 15.0, TEXT_MAIN), BiomeText));
                p.spawn((text_line(&font, 15.0, AMBER), SpeedText));
                p.spawn((text_line(&font, 15.0, TEXT_DIM), ClockText));
                p.spawn((text_line(&font, 13.0, AMBER_DIM), WeatherText));
            });

            // ЛЕВЫЙ НИЗ
            ui.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(16.0),
                    left: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
            ))
            .with_children(|panel| {
                corner_brackets(panel);

                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(3.0),
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn(label(&font, "ЗДОРОВЬЕ", 11.0, AMBER_DIM));
                        bar_track(col, HealthFill, HEALTH_FILL);
                    });

                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(3.0),
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn(label(&font, "ВЫНОСЛИВОСТЬ", 11.0, AMBER_DIM));
                        bar_track(col, StaminaFill, STAMINA_FILL);
                    });

                panel.spawn((
                    Text::new("ИНВЕНТАРЬ"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                ));
                panel.spawn((
                    Text::new("Брёвна: 0  ·  Камни: 0  ·  Трава: 0  ·  Ветки: 0"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(TEXT_MAIN),
                    InventoryText,
                ));
            });

            // ПРАВЫЙ ВЕРХ — компас
            ui.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(12.0),
                    right: Val::Px(12.0),
                    width: Val::Px(110.0),
                    height: Val::Px(110.0),
                    border: UiRect::all(Val::Px(1.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
            ))
            .with_children(|p| {
                corner_brackets(p);
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(2.0),
                        ..default()
                    },
                    label(&font, "С", 12.0, AMBER),
                ));
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: Val::Px(2.0),
                        ..default()
                    },
                    label(&font, "Ю", 12.0, TEXT_DIM),
                ));
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(4.0),
                        ..default()
                    },
                    label(&font, "З", 12.0, TEXT_DIM),
                ));
                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        right: Val::Px(4.0),
                        ..default()
                    },
                    label(&font, "В", 12.0, TEXT_DIM),
                ));

                p.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    UiTransform::default(),
                    CompassNeedle,
                ))
                .with_children(|needle| {
                    needle.spawn(label(&font, "▲", 26.0, AMBER));
                });
            });

            // ПРИЦЕЛ
            ui.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(20.0),
                    height: Val::Px(20.0),
                    margin: UiRect {
                        left: Val::Px(-10.0),
                        top: Val::Px(-10.0),
                        ..default()
                    },
                    ..default()
                },
                Crosshair,
            ))
            .with_children(|p| {
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(9.0), top: Val::Px(9.0), width: Val::Px(2.0), height: Val::Px(2.0), ..default() }, BackgroundColor(AMBER)));
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(9.0), top: Val::Px(0.0), width: Val::Px(2.0), height: Val::Px(6.0), ..default() }, BackgroundColor(AMBER_DIM)));
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(9.0), top: Val::Px(14.0), width: Val::Px(2.0), height: Val::Px(6.0), ..default() }, BackgroundColor(AMBER_DIM)));
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(9.0), width: Val::Px(6.0), height: Val::Px(2.0), ..default() }, BackgroundColor(AMBER_DIM)));
                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(14.0), top: Val::Px(9.0), width: Val::Px(6.0), height: Val::Px(2.0), ..default() }, BackgroundColor(AMBER_DIM)));
            });

            // ШКАЛА АТАКИ
            ui.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    margin: UiRect {
                        left: Val::Px(-120.0),
                        top: Val::Px(-90.0),
                        ..default()
                    },
                    width: Val::Px(240.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(3.0),
                    ..default()
                },
                Visibility::Hidden,
                TargetHpRoot,
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(""),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                    TargetHpLabel,
                ));
                p.spawn((
                    Node {
                        width: Val::Px(240.0),
                        height: Val::Px(10.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(GLASS_BORDER),
                    BackgroundColor(BAR_BACK),
                ))
                .with_children(|track| {
                    track.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            min_width: Val::Px(0.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(TARGET_FILL_OK),
                        TargetHpFill,
                    ));
                });
            });

            // ПОДСКАЗКА ВНИЗУ
            ui.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(14.0),
                    left: Val::Percent(50.0),
                    margin: UiRect {
                        left: Val::Px(-560.0),
                        ..default()
                    },
                    padding: UiRect::new(
                        Val::Px(14.0), Val::Px(6.0),
                        Val::Px(14.0), Val::Px(6.0),
                    ),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
                Text::new("WASD · ЛКМ атака · I инвентарь · C крафт · B строить · J журнал · M метка · N удалить · 1–4 скорость · Space прыжок · Shift нырок · V вид · F2 графика · F5 save · F9 load · Esc пауза"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(TEXT_DIM),
            ));
        });
}

// ==================== ОБНОВЛЕНИЕ ====================

fn update_fps(
    diagnostics: Res<bevy::diagnostic::DiagnosticsStore>,
    mut query: Query<&mut Text, With<FpsText>>,
) {
    if let Ok(mut text) = query.single_mut() {
        if let Some(fps) = diagnostics.get(&bevy::diagnostic::FrameTimeDiagnosticsPlugin::FPS) {
            if let Some(value) = fps.smoothed() {
                **text = format!("FPS      {:.0}", value);
            }
        }
    }
}

fn update_seed(seed: Option<Res<WorldSeed>>, mut q: Query<&mut Text, With<SeedText>>) {
    if let Ok(mut text) = q.single_mut() {
        if let Some(s) = seed {
            **text = format!("SEED     0x{:016X}", s.0);
        } else {
            **text = "SEED     —".to_string();
        }
    }
}

fn update_coords_and_biome(
    player_query: Query<&Transform, With<Player>>,
    map: Res<WorldMap>,
    mut coords_q: Query<&mut Text, (With<CoordsText>, Without<BiomeText>)>,
    mut biome_q: Query<&mut Text, (With<BiomeText>, Without<CoordsText>)>,
) {
    let Ok(transform) = player_query.single() else {
        return;
    };
    let pos = transform.translation;

    if let Ok(mut text) = coords_q.single_mut() {
        **text = format!("ПОЗИЦИЯ  {:.0} / {:.0} / {:.0}", pos.x, pos.y, pos.z);
    }

    if let Ok(mut text) = biome_q.single_mut() {
        let s = map.sample(pos.x, pos.z);
        **text = format!(
            "{}  {:.0}°C  вл.{:.0}%",
            s.biome.name(),
            s.temperature,
            s.moisture * 100.0
        );
    }
}

fn update_speed(player_q: Query<&Player>, mut q: Query<&mut Text, With<SpeedText>>) {
    let Ok(player) = player_q.single() else {
        return;
    };
    if let Ok(mut text) = q.single_mut() {
        let mode_name = if player.swimming {
            "Плавание"
        } else {
            player.speed_mode.name()
        };
        **text = format!("РЕЖИМ    {}  {:.1} м/с", mode_name, player.current_speed);
    }
}

fn update_clock(
    cycle: Res<crate::day_night::DayNightCycle>,
    mut q: Query<&mut Text, With<ClockText>>,
) {
    if let Ok(mut text) = q.single_mut() {
        let hours = cycle.time * 24.0;
        let h = hours.floor() as u32;
        let m = ((hours - hours.floor()) * 60.0) as u32;
        let phase = if (6..20).contains(&h) { "☼" } else { "☾" };
        **text = format!("ВРЕМЯ    {:02}:{:02} {}", h, m, phase);
    }
}

fn update_weather_text(info: Res<WeatherInfo>, mut q: Query<&mut Text, With<WeatherText>>) {
    if !info.is_changed() {
        return;
    }
    if let Ok(mut text) = q.single_mut() {
        **text = format!("ПОГОДА  {}", info.0);
    }
}

fn update_compass(
    player_q: Query<&Player>,
    mut needle_q: Query<&mut UiTransform, With<CompassNeedle>>,
) {
    let Ok(player) = player_q.single() else {
        return;
    };
    let Ok(mut tr) = needle_q.single_mut() else {
        return;
    };
    tr.rotation = Rot2::radians(-player.yaw);
}

fn update_bars(
    player_q: Query<&Player>,
    mut health_q: Query<
        (&mut Node, &mut BackgroundColor),
        (With<HealthFill>, Without<StaminaFill>),
    >,
    mut stamina_q: Query<
        (&mut Node, &mut BackgroundColor),
        (With<StaminaFill>, Without<HealthFill>),
    >,
) {
    let Ok(player) = player_q.single() else {
        return;
    };

    let hp = player.health_ratio();
    if let Ok((mut node, mut bg)) = health_q.single_mut() {
        node.width = Val::Percent(hp * 100.0);
        bg.0 = if hp > 0.5 {
            HEALTH_FILL
        } else {
            Color::srgb(0.92, 0.32 + hp * 0.5, 0.26 + hp * 0.3)
        };
    }

    let st = player.stamina_ratio();
    if let Ok((mut node, mut bg)) = stamina_q.single_mut() {
        node.width = Val::Percent(st * 100.0);
        bg.0 = if st > 0.25 {
            STAMINA_FILL
        } else {
            Color::srgb(0.88, 0.56, 0.16)
        };
    }
}

fn update_inventory(inv: Res<Inventory>, mut q: Query<&mut Text, With<InventoryText>>) {
    if !inv.is_changed() {
        return;
    }
    if let Ok(mut text) = q.single_mut() {
        let mut parts: Vec<String> = Vec::new();
        for k in ItemKind::base_all() {
            parts.push(format!("{}: {}", k.short(), inv.get(*k)));
        }
        **text = parts.join("  ·  ");
    }
}

fn update_target_hp(
    target: Res<CombatTarget>,
    mut root_q: Query<&mut Visibility, With<TargetHpRoot>>,
    mut fill_q: Query<(&mut Node, &mut BackgroundColor), With<TargetHpFill>>,
    mut label_q: Query<&mut Text, With<TargetHpLabel>>,
) {
    let Ok(mut vis) = root_q.single_mut() else {
        return;
    };
    if !target.active {
        *vis = Visibility::Hidden;
        return;
    }
    *vis = Visibility::Visible;

    let ratio = if target.max_hp > 0.0 {
        (target.hp / target.max_hp).clamp(0.0, 1.0)
    } else {
        0.0
    };

    if let Ok((mut node, mut bg)) = fill_q.single_mut() {
        node.width = Val::Percent(ratio * 100.0);
        bg.0 = if ratio > 0.35 {
            TARGET_FILL_OK
        } else {
            TARGET_FILL_LOW
        };
    }

    if let Ok(mut text) = label_q.single_mut() {
        **text = format!("{}   {:.0} / {:.0}", target.label, target.hp, target.max_hp);
    }
}

fn sync_hud_visibility(
    state: Res<State<GameState>>,
    mut query: Query<&mut Visibility, With<HudRoot>>,
) {
    let visible = !matches!(*state.get(), GameState::MainMenu);
    for mut vis in query.iter_mut() {
        *vis = if visible {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_hud)
            .add_systems(
                Update,
                (
                    update_fps,
                    update_seed,
                    update_speed,
                    update_clock,
                    update_weather_text,
                    update_compass,
                    update_bars,
                    update_inventory,
                    update_target_hp,
                ),
            )
            .add_systems(
                Update,
                update_coords_and_biome.run_if(in_state(GameState::Playing)),
            )
            .add_systems(Update, sync_hud_visibility);
    }
}
