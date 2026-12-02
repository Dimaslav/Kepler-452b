use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::state::GameState;

// FIX: Escape больше не открывает паузу, если открыт другой UI
// или идёт preview здания.
use crate::building::{BuildPreview, BuildingUiOpen};
use crate::crafting::CraftingUiOpen;
use crate::inventory::InventoryUiOpen;
use crate::journal::JournalUiOpen;
use crate::settings::SettingsUiOpen;

// ==================== МАРКЕРЫ ====================

#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
struct MainMenuRoot;

#[derive(Component)]
struct ResumeButton;

#[derive(Component)]
struct ToMenuButton;

#[derive(Component)]
struct PlayButton;

#[derive(Component)]
struct QuitButton;

// ==================== ПАЛИТРА ====================

const BTN_IDLE: Color = Color::srgba(0.05, 0.07, 0.10, 0.85);
const BTN_HOVER: Color = Color::srgba(0.20, 0.16, 0.08, 0.95);
const BTN_PRESSED: Color = Color::srgba(0.35, 0.25, 0.10, 1.0);
const BTN_BORDER: Color = Color::srgba(1.0, 0.75, 0.35, 0.45);
const ACCENT_BORDER: Color = Color::srgba(1.0, 0.78, 0.35, 0.9);
const MENU_BG: Color = Color::srgba(0.02, 0.03, 0.05, 0.82);
const AMBER: Color = Color::srgb(1.0, 0.78, 0.35);
const TEXT_DIM: Color = Color::srgba(0.75, 0.82, 0.92, 0.85);

// ==================== ПОМОЩНИКИ ====================

fn menu_button_style() -> Node {
    Node {
        width: Val::Px(280.0),
        height: Val::Px(56.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border: UiRect::all(Val::Px(1.0)),
        ..default()
    }
}

fn button_text(font: &Handle<Font>, text: &str, size: f32) -> impl Bundle {
    (
        Text::new(text.to_string()),
        TextFont {
            font: FontSource::Handle(font.clone()),
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(Color::WHITE),
    )
}

fn release_cursor(mut cursor_options: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut cursor) = cursor_options.single_mut() {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    }
}

fn capture_cursor(mut cursor_options: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut cursor) = cursor_options.single_mut() {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

// ==================== ГЛАВНОЕ МЕНЮ ====================

fn setup_main_menu(mut commands: Commands, server: Res<AssetServer>) {
    let font = server.load("fonts/font.ttf");

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(MENU_BG),
            MainMenuRoot,
            Visibility::Visible,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("— · ─────── · —"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.78, 0.35, 0.5)),
            ));

            parent.spawn((
                Text::new("∞  БЕСКОНЕЧНАЯ ПЛАНЕТА"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(50.0),
                    ..default()
                },
                TextColor(AMBER),
            ));

            parent.spawn((
                Text::new("ХРОНИКИ БОЖЕСТВА"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(17.0),
                    ..default()
                },
                TextColor(TEXT_DIM),
            ));

            parent.spawn(Node {
                height: Val::Px(26.0),
                ..default()
            });

            parent
                .spawn((Button, menu_button_style(), PlayButton))
                .insert(BackgroundColor(BTN_IDLE))
                .insert(BorderColor::all(ACCENT_BORDER))
                .with_children(|p| {
                    p.spawn(button_text(&font, "ИГРАТЬ", 24.0));
                });

            parent
                .spawn((Button, menu_button_style(), QuitButton))
                .insert(BackgroundColor(BTN_IDLE))
                .insert(BorderColor::all(BTN_BORDER))
                .with_children(|p| {
                    p.spawn(button_text(&font, "ВЫХОД", 24.0));
                });

            parent.spawn(Node {
                height: Val::Px(26.0),
                ..default()
            });

            parent.spawn((
                Text::new("1–4 режим скорости · WASD движение · Space прыжок · V вид · F2 графика"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(TEXT_DIM),
            ));

            parent.spawn((
                Text::new("Нажмите Enter или «ИГРАТЬ»"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.78, 0.35, 0.75)),
            ));

            parent.spawn((
                Text::new("— · ─────── · —"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.78, 0.35, 0.5)),
            ));
        });
}

fn sync_main_menu_visibility(
    state: Res<State<GameState>>,
    mut q: Query<&mut Visibility, With<MainMenuRoot>>,
) {
    let Ok(mut vis) = q.single_mut() else { return };
    *vis = if *state.get() == GameState::MainMenu {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
}

fn main_menu_interaction(
    mut interaction_query: Query<
        (
            &mut BackgroundColor,
            &mut BorderColor,
            Has<Pressed>,
            Has<Hovered>,
            Option<&PlayButton>,
            Option<&QuitButton>,
        ),
        (Changed<Pressed>, With<Button>),
    >,
    mut next_state: ResMut<NextState<GameState>>,
    mut app_exit: MessageWriter<AppExit>,
) {
    for (mut color, mut border, pressed, hovered, play, quit) in &mut interaction_query {
        if pressed {
            *color = BackgroundColor(BTN_PRESSED);
            *border = BorderColor::all(ACCENT_BORDER);
            if play.is_some() {
                info!(">>> ЗАПУСК ИГРЫ (кнопка «Играть»)");
                next_state.set(GameState::Playing);
            }
            if quit.is_some() {
                app_exit.write(AppExit::Success);
            }
        } else if hovered {
            *color = BackgroundColor(BTN_HOVER);
            *border = BorderColor::all(ACCENT_BORDER);
        } else {
            *color = BackgroundColor(BTN_IDLE);
            *border = if play.is_some() {
                BorderColor::all(ACCENT_BORDER)
            } else {
                BorderColor::all(BTN_BORDER)
            };
        }
    }
}

// ==================== МЕНЮ ПАУЗЫ ====================

fn setup_pause_menu(mut commands: Commands, server: Res<AssetServer>) {
    let font = server.load("fonts/font.ttf");

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(14.0),
                ..default()
            },
            BackgroundColor(MENU_BG),
            PauseMenuRoot,
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("— · ─────── · —"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.78, 0.35, 0.5)),
            ));

            parent.spawn((
                Text::new("ПАУЗА"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(46.0),
                    ..default()
                },
                TextColor(AMBER),
            ));

            parent.spawn(Node {
                height: Val::Px(20.0),
                ..default()
            });

            parent
                .spawn((Button, menu_button_style(), ResumeButton))
                .insert(BackgroundColor(BTN_IDLE))
                .insert(BorderColor::all(ACCENT_BORDER))
                .with_children(|p| {
                    p.spawn(button_text(&font, "ПРОДОЛЖИТЬ", 24.0));
                });

            parent
                .spawn((Button, menu_button_style(), ToMenuButton))
                .insert(BackgroundColor(BTN_IDLE))
                .insert(BorderColor::all(BTN_BORDER))
                .with_children(|p| {
                    p.spawn(button_text(&font, "В ГЛАВНОЕ МЕНЮ", 24.0));
                });

            parent
                .spawn((Button, menu_button_style(), QuitButton))
                .insert(BackgroundColor(BTN_IDLE))
                .insert(BorderColor::all(BTN_BORDER))
                .with_children(|p| {
                    p.spawn(button_text(&font, "ВЫХОД", 24.0));
                });

            parent.spawn(Node {
                height: Val::Px(14.0),
                ..default()
            });

            parent.spawn((
                Text::new("Нажмите Esc, чтобы продолжить"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(TEXT_DIM),
            ));

            parent.spawn((
                Text::new("— · ─────── · —"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.78, 0.35, 0.5)),
            ));
        });
}

fn sync_pause_menu_visibility(
    state: Res<State<GameState>>,
    mut q: Query<&mut Visibility, With<PauseMenuRoot>>,
) {
    let Ok(mut vis) = q.single_mut() else { return };
    *vis = if *state.get() == GameState::Paused {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
}

fn pause_menu_interaction(
    mut interaction_query: Query<
        (
            &mut BackgroundColor,
            &mut BorderColor,
            Has<Pressed>,
            Has<Hovered>,
            Option<&ResumeButton>,
            Option<&ToMenuButton>,
            Option<&QuitButton>,
        ),
        (Changed<Pressed>, With<Button>),
    >,
    mut next_state: ResMut<NextState<GameState>>,
    mut app_exit: MessageWriter<AppExit>,
) {
    for (mut color, mut border, pressed, hovered, resume, to_menu, quit) in &mut interaction_query {
        if pressed {
            *color = BackgroundColor(BTN_PRESSED);
            *border = BorderColor::all(ACCENT_BORDER);
            if resume.is_some() {
                next_state.set(GameState::Playing);
            }
            if to_menu.is_some() {
                next_state.set(GameState::MainMenu);
            }
            if quit.is_some() {
                app_exit.write(AppExit::Success);
            }
        } else if hovered {
            *color = BackgroundColor(BTN_HOVER);
            *border = BorderColor::all(ACCENT_BORDER);
        } else {
            *color = BackgroundColor(BTN_IDLE);
            *border = if resume.is_some() {
                BorderColor::all(ACCENT_BORDER)
            } else {
                BorderColor::all(BTN_BORDER)
            };
        }
    }
}

// ==================== КЛАВИШИ СОСТОЯНИЙ ====================

fn menu_shortcut_start(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    current_state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if *current_state.get() == GameState::MainMenu
        && (keyboard_input.just_pressed(KeyCode::Enter)
            || keyboard_input.just_pressed(KeyCode::NumpadEnter))
    {
        info!(">>> ЗАПУСК ИГРЫ (Enter)");
        next_state.set(GameState::Playing);
    }
}

fn log_entered_playing() {
    info!(">>> СОСТОЯНИЕ: Игра (Playing) — управление активно");
}

// FIX: Escape больше не открывает паузу, если что-то другое уже
// перехватило эту клавишу:
//   * build preview активен (cancel_build обработает);
//   * открыто меню строительства;
//   * открыт крафт/журнал/инвентарь/настройки.
fn toggle_pause(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    current_state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
    build_preview: Res<BuildPreview>,
    building_ui: Res<BuildingUiOpen>,
    crafting_ui: Res<CraftingUiOpen>,
    journal_ui: Res<JournalUiOpen>,
    inventory_ui: Res<InventoryUiOpen>,
    settings_ui: Res<SettingsUiOpen>,
) {
    if !keyboard_input.just_pressed(KeyCode::Escape) {
        return;
    }

    // Кто-то другой обрабатывает Esc — уступаем.
    if build_preview.kind.is_some()
        || building_ui.0
        || crafting_ui.0
        || journal_ui.0
        || inventory_ui.0
        || settings_ui.0
    {
        return;
    }

    info!(">>> ESC нажат в состоянии {:?}", current_state.get());
    match current_state.get() {
        GameState::Playing => {
            next_state.set(GameState::Paused);
            info!(">>> → ПАУЗА");
        }
        GameState::Paused => {
            next_state.set(GameState::Playing);
            info!(">>> → ИГРА");
        }
        GameState::MainMenu => {}
    }
}

// ==================== ПЛАГИН ====================

pub struct PausePlugin;

impl Plugin for PausePlugin {
    fn build(&self, app: &mut App) {
        use bevy::state::condition::in_state;

        app.add_systems(Startup, (setup_main_menu, setup_pause_menu).chain())
            .add_systems(OnEnter(GameState::MainMenu), release_cursor)
            .add_systems(OnEnter(GameState::Paused), release_cursor)
            .add_systems(
                OnEnter(GameState::Playing),
                (capture_cursor, log_entered_playing),
            )
            .add_systems(
                Update,
                (
                    sync_main_menu_visibility,
                    sync_pause_menu_visibility,
                    toggle_pause,
                    menu_shortcut_start,
                ),
            )
            .add_systems(
                Update,
                pause_menu_interaction.run_if(in_state(GameState::Paused)),
            )
            .add_systems(
                Update,
                main_menu_interaction.run_if(in_state(GameState::MainMenu)),
            );
    }
}
