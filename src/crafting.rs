//! Крафт Kepler-442b: рецепты, станции, UI.
//!
//! Вход — `ItemKind` (расширенный). Рецепт — 1 выход + N входов +
//! опциональная станция. UI вызывается по `KeyC`, выглядит как
//! inventory.rs: сетка рецептов, кнопка «Создать».

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::inventory::{Inventory, InventoryUiOpen, ItemKind};
use crate::player::Player;
use crate::state::GameState;
use crate::world::WorldMap;

// ==================== РЕЦЕПТЫ ====================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Station {
    Hand,
    Workbench,
}

impl Station {
    pub fn name(&self) -> &'static str {
        match self {
            Station::Hand => "руками",
            Station::Workbench => "у верстака",
        }
    }
}

#[derive(Clone)]
pub struct Recipe {
    pub output: (ItemKind, u32),
    pub inputs: Vec<(ItemKind, u32)>,
    pub station: Station,
}

#[derive(Resource)]
pub struct Recipes(pub Vec<Recipe>);

fn default_recipes() -> Recipes {
    use ItemKind::*;
    Recipes(vec![
        Recipe {
            output: (Plank, 4),
            inputs: vec![(Log, 1)],
            station: Station::Hand,
        },
        Recipe {
            output: (Rope, 2),
            inputs: vec![(Grass, 3)],
            station: Station::Hand,
        },
        Recipe {
            output: (Torch, 1),
            inputs: vec![(Branch, 1), (Grass, 1)],
            station: Station::Hand,
        },
        Recipe {
            output: (Campfire, 1),
            inputs: vec![(Log, 3), (Stone, 2)],
            station: Station::Hand,
        },
        Recipe {
            output: (Axe, 1),
            inputs: vec![(Log, 2), (Stone, 3), (Rope, 1)],
            station: Station::Workbench,
        },
        Recipe {
            output: (Pickaxe, 1),
            inputs: vec![(Log, 2), (Stone, 4), (Rope, 1)],
            station: Station::Workbench,
        },
        Recipe {
            output: (Knife, 1),
            inputs: vec![(Branch, 2), (Stone, 2), (Rope, 1)],
            station: Station::Workbench,
        },
    ])
}

// ==================== УТИЛИТЫ ====================

/// Ищет верстак рядом с игроком (в радиусе 4 м).
fn nearby_station(
    player_q: &Query<&Transform, With<Player>>,
    workbenches: &Query<&Transform, With<WorkbenchTag>>,
) -> Station {
    let Ok(pt) = player_q.single() else {
        return Station::Hand;
    };
    const R2: f32 = 4.0 * 4.0;
    for wt in workbenches {
        if wt.translation.distance_squared(pt.translation) < R2 {
            return Station::Workbench;
        }
    }
    Station::Hand
}

/// Метка для entity «верстак». Ставится при спавне постройки Workbench.
#[derive(Component)]
pub struct WorkbenchTag;

// ==================== UI ====================

#[derive(Resource, Clone, Copy, Default, PartialEq, Eq)]
pub struct CraftingUiOpen(pub bool);

#[derive(Component)]
struct CraftingRoot;

#[derive(Component, Clone, Copy)]
struct CraftButton(usize);

#[derive(Component, Clone, Copy)]
struct CraftButtonLabel(usize);

const GLASS: Color = Color::srgba(0.05, 0.07, 0.10, 0.92);
const GLASS_BORDER: Color = Color::srgba(1.0, 0.75, 0.35, 0.55);
const AMBER: Color = Color::srgb(1.0, 0.78, 0.35);
const AMBER_DIM: Color = Color::srgba(1.0, 0.78, 0.35, 0.6);
const TEXT_MAIN: Color = Color::srgb(0.92, 0.95, 1.0);
const TEXT_DIM: Color = Color::srgba(0.75, 0.82, 0.92, 0.85);
const BTN_IDLE: Color = Color::srgba(0.08, 0.10, 0.14, 0.85);
const BTN_HOVER: Color = Color::srgba(0.20, 0.16, 0.08, 0.95);
const BTN_PRESSED: Color = Color::srgba(0.35, 0.25, 0.10, 1.0);
const BTN_DISABLED: Color = Color::srgba(0.08, 0.08, 0.10, 0.55);
const OK_COLOR: Color = Color::srgb(0.55, 0.90, 0.55);
const NO_COLOR: Color = Color::srgb(0.85, 0.35, 0.30);

fn setup_crafting_ui(mut commands: Commands, server: Res<AssetServer>, recipes: Res<Recipes>) {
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
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            Visibility::Hidden,
            CraftingRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(22.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    min_width: Val::Px(620.0),
                    max_height: Val::Px(600.0),
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("◤  КРАФТ"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(24.0),
                        ..default()
                    },
                    TextColor(AMBER),
                ));
                panel.spawn((
                    Text::new("Нажми C, чтобы закрыть · клик по кнопке — создать · для продвинутых нужен верстак"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                ));
                panel.spawn(Node { height: Val::Px(6.0), ..default() });

                for (idx, recipe) in recipes.0.iter().enumerate() {
                    let input_str = recipe
                        .inputs
                        .iter()
                        .map(|(k, n)| format!("{} {}", n, k.short().to_lowercase()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let out_str = format!(
                        "{} × {}",
                        recipe.output.1,
                        recipe.output.0.name(),
                    );

                    panel
                        .spawn((
                            Button,
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(2.0),
                                padding: UiRect::all(Val::Px(10.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                width: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(BTN_IDLE),
                            BorderColor::all(GLASS_BORDER),
                            CraftButton(idx),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Text::new(out_str),
                                TextFont {
                                    font: FontSource::Handle(font.clone()),
                                    font_size: FontSize::Px(17.0),
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                            b.spawn((
                                Text::new(format!("← {}  ·  {}", input_str, recipe.station.name())),
                                TextFont {
                                    font: FontSource::Handle(font.clone()),
                                    font_size: FontSize::Px(13.0),
                                    ..default()
                                },
                                TextColor(TEXT_DIM),
                                CraftButtonLabel(idx),
                            ));
                        });
                }
            });
        });
}

// ==================== TOGGLE ====================

fn toggle_crafting(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut inv_open: ResMut<InventoryUiOpen>,
    mut open: ResMut<CraftingUiOpen>,
    mut q: Query<&mut Visibility, With<CraftingRoot>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::KeyC) {
        return;
    }
    if *state.get() != GameState::Playing {
        return;
    }
    if !open.0 && inv_open.0 {
        inv_open.0 = false;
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
}

// ==================== INTERACTION ====================

#[allow(clippy::too_many_arguments)]
fn crafting_interaction(
    mut q: Query<
        (
            &CraftButton,
            &mut BackgroundColor,
            Has<Pressed>,
            Has<Hovered>,
        ),
        (Changed<Pressed>, With<Button>),
    >,
    recipes: Res<Recipes>,
    mut inv: ResMut<Inventory>,
    player_q: Query<&Transform, With<Player>>,
    workbenches: Query<&Transform, With<WorkbenchTag>>,
    _map: Res<WorldMap>,
    mut sfx: MessageWriter<crate::audio::PlaySfx>,
) {
    let station = nearby_station(&player_q, &workbenches);

    for (btn, mut color, pressed, hovered) in &mut q {
        let recipe = &recipes.0[btn.0];
        let can = recipe.station == Station::Hand || recipe.station == station;

        if pressed {
            *color = BackgroundColor(BTN_PRESSED);
            if !can {
                continue;
            }
            let ok = recipe.inputs.iter().all(|(k, n)| inv.get(*k) >= *n);
            if !ok {
                continue;
            }
            // Списываем входы.
            for (k, n) in &recipe.inputs {
                inv.try_consume(&[(*k, *n)]);
            }
            inv.add(recipe.output.0, recipe.output.1);
            sfx.write(crate::audio::PlaySfx(crate::audio::SfxKind::Pickup));
            info!(
                target: "ip::craft",
                "Создано: {} × {}",
                recipe.output.1,
                recipe.output.0.name(),
            );
        } else if hovered {
            *color = BackgroundColor(if can { BTN_HOVER } else { BTN_DISABLED });
        } else {
            *color = BackgroundColor(if can { BTN_IDLE } else { BTN_DISABLED });
        }
    }
}

fn update_craft_labels(
    inv: Res<Inventory>,
    recipes: Res<Recipes>,
    player_q: Query<&Transform, With<Player>>,
    workbenches: Query<&Transform, With<WorkbenchTag>>,
    mut q: Query<(&CraftButtonLabel, &mut Text, &mut TextColor)>,
) {
    let station = nearby_station(&player_q, &workbenches);

    for (label, mut text, mut color) in &mut q {
        let recipe = &recipes.0[label.0];
        let has_items = recipe.inputs.iter().all(|(k, n)| inv.get(*k) >= *n);
        let has_station = recipe.station == Station::Hand || recipe.station == station;
        let ok = has_items && has_station;

        let input_str = recipe
            .inputs
            .iter()
            .map(|(k, n)| format!("{} {}", n, k.short().to_lowercase()))
            .collect::<Vec<_>>()
            .join(", ");

        let mark = if ok { "✓" } else { "✗" };
        **text = format!("{mark}  ← {}  ·  {}", input_str, recipe.station.name(),);
        color.0 = if ok { OK_COLOR } else { NO_COLOR };
    }
}

fn force_close_crafting(
    mut open: ResMut<CraftingUiOpen>,
    mut q: Query<&mut Visibility, With<CraftingRoot>>,
) {
    open.0 = false;
    if let Ok(mut vis) = q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

// ==================== ПЛАГИН ====================

pub struct CraftingPlugin;

impl Plugin for CraftingPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(default_recipes())
            .init_resource::<CraftingUiOpen>()
            .add_systems(Startup, setup_crafting_ui)
            .add_systems(
                Update,
                (toggle_crafting, crafting_interaction, update_craft_labels)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(OnEnter(GameState::MainMenu), force_close_crafting)
            .add_systems(OnEnter(GameState::Paused), force_close_crafting);
    }
}
