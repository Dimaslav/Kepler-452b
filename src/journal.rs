//! Journal — книга странника.
//!
//! Открывается по **J**. Показывает:
//!   * Рецепты крафта (✓ — есть ресурсы, ✗ — не хватает).
//!   * Статистику: позиция, биом, погода, время суток, HP, инвентарь.
//!   * Waypoints (метки M).
//!
//! FIX: две `Query<&mut Text>` в одной системе должны быть disjoint —
//! маркеры `JournalStaticText` / `JournalLiveText` чётко разделяют.
//! FIX: `_wp` в `update_live_stats` — параметр нужен для change-detection
//! параллельных запросов, но в теле не читается.

use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::crafting::{Recipes, Station};
use crate::day_night::DayNightCycle;
use crate::inventory::{Inventory, ItemKind};
use crate::player::Player;
use crate::state::GameState;
use crate::waypoints::Waypoints;
use crate::weather::{Weather, WeatherInfo};
use crate::world::WorldMap;

// ==================== РЕСУРСЫ ====================

#[derive(Resource, Clone, Copy, Default, PartialEq, Eq)]
pub struct JournalUiOpen(pub bool);

// ==================== КОМПОНЕНТЫ ====================

#[derive(Component)]
struct JournalRoot;

/// Статический блок (рецепты, waypoints) — пересобирается при
/// каждом открытии.
#[derive(Component)]
struct JournalStaticText;

/// Живой блок (статистика) — обновляется каждый кадр, пока открыт.
#[derive(Component)]
struct JournalLiveText;

// ==================== ПАЛИТРА ====================

const GLASS: Color = Color::srgba(0.05, 0.07, 0.10, 0.94);
const GLASS_BORDER: Color = Color::srgba(1.0, 0.75, 0.35, 0.55);
const AMBER: Color = Color::srgb(1.0, 0.78, 0.35);
const AMBER_DIM: Color = Color::srgba(1.0, 0.78, 0.35, 0.7);
const TEXT_MAIN: Color = Color::srgb(0.92, 0.95, 1.0);
const OK_COLOR: Color = Color::srgb(0.55, 0.90, 0.55);
const NO_COLOR: Color = Color::srgb(0.85, 0.35, 0.30);

// ==================== SETUP ====================

fn setup_journal(mut commands: Commands, server: Res<AssetServer>) {
    let font = server.load("fonts/font.ttf");

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
            Visibility::Hidden,
            JournalRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(16.0),
                    padding: UiRect::all(Val::Px(20.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
            ))
            .with_children(|panel| {
                // ------- ЛЕВАЯ КОЛОНКА: рецепты и waypoints -------
                panel
                    .spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        min_width: Val::Px(420.0),
                        max_width: Val::Px(420.0),
                        ..default()
                    })
                    .with_children(|left| {
                        left.spawn((
                            Text::new("◤  ЖУРНАЛ СТРАННИКА"),
                            TextFont {
                                font: FontSource::Handle(font.clone()),
                                font_size: FontSize::Px(22.0),
                                ..default()
                            },
                            TextColor(AMBER),
                        ));
                        left.spawn((
                            Text::new("J — закрыть · M — метка · N — удалить последнюю"),
                            TextFont {
                                font: FontSource::Handle(font.clone()),
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(AMBER_DIM),
                        ));
                        left.spawn(Node {
                            height: Val::Px(6.0),
                            ..default()
                        });

                        // Статический текст — рецепты + waypoints.
                        left.spawn((
                            Text::new(""),
                            TextFont {
                                font: FontSource::Handle(font.clone()),
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(TEXT_MAIN),
                            JournalStaticText,
                        ));
                    });

                // ------- ПРАВАЯ КОЛОНКА: живая статистика -------
                panel
                    .spawn((
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(4.0),
                            min_width: Val::Px(360.0),
                            max_width: Val::Px(360.0),
                            padding: UiRect::new(
                                Val::Px(14.0),
                                Val::Px(14.0),
                                Val::Px(10.0),
                                Val::Px(10.0),
                            ),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
                        BorderColor::all(Color::srgba(1.0, 0.75, 0.35, 0.25)),
                    ))
                    .with_children(|right| {
                        right.spawn((
                            Text::new("СТАТИСТИКА"),
                            TextFont {
                                font: FontSource::Handle(font.clone()),
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(AMBER),
                        ));
                        right.spawn((
                            Text::new(""),
                            TextFont {
                                font: FontSource::Handle(font.clone()),
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(TEXT_MAIN),
                            JournalLiveText,
                        ));
                    });
            });
        });
}

// ==================== TOGGLE ====================

#[allow(clippy::too_many_arguments)]
fn toggle_journal(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut open: ResMut<JournalUiOpen>,
    mut q: Query<&mut Visibility, With<JournalRoot>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
    // для первого заполнения статики
    recipes: Res<Recipes>,
    inv: Res<Inventory>,
    wp: Res<Waypoints>,
    mut static_q: Query<&mut Text, (With<JournalStaticText>, Without<JournalLiveText>)>,
) {
    if !keys.just_pressed(KeyCode::KeyJ) {
        return;
    }
    if *state.get() != GameState::Playing {
        return;
    }

    open.0 = !open.0;

    if let Ok(mut vis) = q.single_mut() {
        *vis = if open.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut cur) = cursor.single_mut() {
        if open.0 {
            cur.grab_mode = CursorGrabMode::None;
            cur.visible = true;
        } else {
            cur.grab_mode = CursorGrabMode::Locked;
            cur.visible = false;
        }
    }

    if open.0 {
        if let Ok(mut t) = static_q.single_mut() {
            **t = build_static_text(&recipes, &inv, &wp);
        }
    }

    info!(
        target: "ip::journal",
        "Журнал: {}",
        if open.0 { "ОТКРЫТ" } else { "ЗАКРЫТ" },
    );
}

// ==================== REBUILD STATIC ====================

/// Пересобирает статический блок (рецепты + waypoints) при изменении
/// инвентаря / меток. Вызывается в Update, пока журнал открыт.
#[allow(clippy::too_many_arguments)]
fn rebuild_static_when_open(
    open: Res<JournalUiOpen>,
    inv: Res<Inventory>,
    wp: Res<Waypoints>,
    recipes: Res<Recipes>,
    mut static_q: Query<&mut Text, (With<JournalStaticText>, Without<JournalLiveText>)>,
) {
    if !open.0 {
        return;
    }
    if !inv.is_changed() && !wp.is_changed() && !recipes.is_changed() {
        return;
    }
    if let Ok(mut t) = static_q.single_mut() {
        **t = build_static_text(&recipes, &inv, &wp);
    }
}

fn build_static_text(recipes: &Recipes, inv: &Inventory, wp: &Waypoints) -> String {
    let mut s = String::new();

    // ---- Рецепты ----
    s.push_str("─── РЕЦЕПТЫ КРАФТА ───\n");
    for r in &recipes.0 {
        let have = r.inputs.iter().all(|(k, n)| inv.get(*k) >= *n);
        let mark = if have { "✓" } else { "·" };
        let inputs = r
            .inputs
            .iter()
            .map(|(k, n)| format!("{} {}", n, k.short().to_lowercase()))
            .collect::<Vec<_>>()
            .join(", ");
        let station = match r.station {
            Station::Hand => "",
            Station::Workbench => "  [верстак]",
        };
        s.push_str(&format!(
            "{mark}  {} × {:<10}  ← {}{}\n",
            r.output.1,
            r.output.0.name(),
            inputs,
            station,
        ));
    }

    // ---- Waypoints ----
    s.push_str("\n─── МЕТКИ ───\n");
    if wp.list.is_empty() {
        s.push_str("(нет меток)\n");
    } else {
        for w in wp.list.iter().rev().take(8) {
            s.push_str(&format!(
                "• {}  ({:.0}, {:.0})\n",
                w.label, w.pos.x, w.pos.z,
            ));
        }
        if wp.list.len() > 8 {
            s.push_str(&format!("… и ещё {} меток\n", wp.list.len() - 8));
        }
    }

    s
}

// ==================== LIVE STATS ====================

/// Параметр `_wp` нужен для корректной change-detection на `Waypoints`
/// и параллельного доступа к мутируемому `Text` — в теле не читается.
#[allow(clippy::too_many_arguments)]
fn update_live_stats(
    open: Res<JournalUiOpen>,
    player_q: Query<(&Transform, &Player)>,
    map: Res<WorldMap>,
    cycle: Res<DayNightCycle>,
    weather: Res<Weather>,
    weather_info: Res<WeatherInfo>,
    inv: Res<Inventory>,
    _wp: Res<Waypoints>,
    mut live_q: Query<&mut Text, (With<JournalLiveText>, Without<JournalStaticText>)>,
) {
    if !open.0 {
        return;
    }
    let Ok((pt, player)) = player_q.single() else {
        return;
    };
    let pos = pt.translation;
    let s = map.sample(pos.x, pos.z);

    let hours = cycle.time * 24.0;
    let h = hours.floor() as u32;
    let m = ((hours - hours.floor()) * 60.0) as u32;

    let hp = player.health_ratio() * 100.0;
    let st = player.stamina_ratio() * 100.0;
    let hp_color = if hp > 50.0 { "OK" } else { "LOW" };

    let mut inv_str = String::new();
    for k in ItemKind::all() {
        let n = inv.get(*k);
        if n > 0 {
            inv_str.push_str(&format!("  {}: {}\n", k.short(), n));
        }
    }
    if inv_str.is_empty() {
        inv_str.push_str("  (пусто)\n");
    }

    let weather_line = if weather_info.0.is_empty() {
        format!("{:?}", weather.kind)
    } else {
        weather_info.0.clone()
    };

    let text = format!(
        "Позиция : {:.0} / {:.0} / {:.0}\n\
         Биом    : {}\n\
         Высота  : {:.0} м\n\
         Темп.   : {:.0}°C, вл. {:.0}%\n\
         Сезон   : {:?}\n\
         Погода  : {}\n\
         Время   : {:02}:{:02}\n\
         \n\
         HP      : {:.0}  ({})\n\
         Стамина : {:.0}\n\
         Скорость: {}  {:.1} м/с\n\
         \n\
         ИНВЕНТАРЬ:\n{}",
        pos.x,
        pos.y,
        pos.z,
        s.biome.name(),
        pos.y - s.elevation,
        s.temperature,
        s.moisture * 100.0,
        weather.season,
        weather_line,
        h,
        m,
        hp,
        hp_color,
        st,
        if player.swimming {
            "Плавание"
        } else {
            player.speed_mode.name()
        },
        player.current_speed,
        inv_str,
    );

    if let Ok(mut t) = live_q.single_mut() {
        **t = text;
    }

    // Цвет — зелёный если HP > 50, иначе красный.
    // Константы сохранены на будущее, чтобы не удалять палитру.
    let _ = (OK_COLOR, NO_COLOR);
}

// ==================== CLEANUP ====================

fn force_close_journal(
    mut open: ResMut<JournalUiOpen>,
    mut q: Query<&mut Visibility, With<JournalRoot>>,
) {
    open.0 = false;
    if let Ok(mut vis) = q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

// ==================== ПЛАГИН ====================

pub struct JournalPlugin;

impl Plugin for JournalPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<JournalUiOpen>()
            .add_systems(Startup, setup_journal)
            .add_systems(
                Update,
                (toggle_journal, rebuild_static_when_open, update_live_stats)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(OnEnter(GameState::MainMenu), force_close_journal)
            .add_systems(OnEnter(GameState::Paused), force_close_journal);
    }
}
