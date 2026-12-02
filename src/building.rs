//! Постройка: 4 больших здания + 8 модульных блоков.
//!
//! Цвета материалов — `graphics::palette::building`.
//! Цвета UI — локальные константы (совпадают с `ui`).

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::crafting::WorkbenchTag;
use crate::graphics::palette::building as bpal;
use crate::inventory::{Inventory, InventoryUiOpen, ItemKind};
use crate::player::Player;
use crate::state::GameState;
use crate::world::WorldMap;

// ==================== ТИПЫ ====================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildingKind {
    Simple,
    Medium,
    Insulated,
    Excellent,
    Wall,
    Floor,
    Roof,
    Door,
    Fence,
    Workbench,
    Chest,
    Bed,
}

impl BuildingKind {
    pub fn all() -> &'static [BuildingKind] {
        &[
            BuildingKind::Simple,
            BuildingKind::Medium,
            BuildingKind::Insulated,
            BuildingKind::Excellent,
            BuildingKind::Wall,
            BuildingKind::Floor,
            BuildingKind::Roof,
            BuildingKind::Door,
            BuildingKind::Fence,
            BuildingKind::Workbench,
            BuildingKind::Chest,
            BuildingKind::Bed,
        ]
    }

    pub fn is_modular(&self) -> bool {
        matches!(
            self,
            BuildingKind::Wall
                | BuildingKind::Floor
                | BuildingKind::Roof
                | BuildingKind::Door
                | BuildingKind::Fence
                | BuildingKind::Workbench
                | BuildingKind::Chest
                | BuildingKind::Bed
        )
    }

    pub fn name(&self) -> &'static str {
        match self {
            BuildingKind::Simple => "Простое жильё",
            BuildingKind::Medium => "Среднее жильё",
            BuildingKind::Insulated => "Утеплённое жильё",
            BuildingKind::Excellent => "Отличное жильё",
            BuildingKind::Wall => "Стена",
            BuildingKind::Floor => "Пол",
            BuildingKind::Roof => "Крыша",
            BuildingKind::Door => "Дверь",
            BuildingKind::Fence => "Забор",
            BuildingKind::Workbench => "Верстак",
            BuildingKind::Chest => "Сундук",
            BuildingKind::Bed => "Кровать",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            BuildingKind::Simple => "Только из брёвен",
            BuildingKind::Medium => "Брёвна + камень",
            BuildingKind::Insulated => "Брёвна + камень + трава",
            BuildingKind::Excellent => "Всё вместе, большое",
            BuildingKind::Wall => "Стена 2×2×2.5 м",
            BuildingKind::Floor => "Пол 2×2 м",
            BuildingKind::Roof => "Крыша с нависанием",
            BuildingKind::Door => "Дверь в проёме",
            BuildingKind::Fence => "Секция забора 2 м",
            BuildingKind::Workbench => "Открывает крафт рядом",
            BuildingKind::Chest => "Хранилище (декор)",
            BuildingKind::Bed => "Место отдыха (декор)",
        }
    }

    pub fn cost(&self) -> &'static [(ItemKind, u32)] {
        match self {
            BuildingKind::Simple => &[(ItemKind::Log, 10)],
            BuildingKind::Medium => &[(ItemKind::Log, 15), (ItemKind::Stone, 10)],
            BuildingKind::Insulated => &[
                (ItemKind::Log, 20),
                (ItemKind::Stone, 15),
                (ItemKind::Grass, 20),
            ],
            BuildingKind::Excellent => &[
                (ItemKind::Log, 30),
                (ItemKind::Stone, 25),
                (ItemKind::Grass, 30),
                (ItemKind::Branch, 20),
            ],
            BuildingKind::Wall => &[(ItemKind::Log, 2)],
            BuildingKind::Floor => &[(ItemKind::Log, 1), (ItemKind::Stone, 1)],
            BuildingKind::Roof => &[(ItemKind::Log, 1), (ItemKind::Grass, 3)],
            BuildingKind::Door => &[(ItemKind::Log, 1), (ItemKind::Plank, 2)],
            BuildingKind::Fence => &[(ItemKind::Branch, 3)],
            BuildingKind::Workbench => &[(ItemKind::Log, 2), (ItemKind::Plank, 2)],
            BuildingKind::Chest => &[(ItemKind::Log, 2), (ItemKind::Plank, 2)],
            BuildingKind::Bed => &[(ItemKind::Log, 2), (ItemKind::Grass, 3)],
        }
    }

    pub fn cost_string(&self) -> String {
        let parts: Vec<String> = self
            .cost()
            .iter()
            .map(|(k, n)| format!("{} {}", n, k.short().to_lowercase()))
            .collect();
        parts.join(", ")
    }

    pub fn footprint(&self) -> Vec3 {
        match self {
            BuildingKind::Simple => Vec3::new(4.6, 2.8, 4.6),
            BuildingKind::Medium => Vec3::new(5.0, 3.2, 5.0),
            BuildingKind::Insulated => Vec3::new(6.2, 4.0, 6.2),
            BuildingKind::Excellent => Vec3::new(8.4, 5.5, 8.4),
            BuildingKind::Wall => Vec3::new(2.0, 2.5, 0.2),
            BuildingKind::Floor => Vec3::new(2.0, 0.12, 2.0),
            BuildingKind::Roof => Vec3::new(2.4, 0.15, 2.4),
            BuildingKind::Door => Vec3::new(1.2, 2.2, 0.15),
            BuildingKind::Fence => Vec3::new(2.0, 1.2, 0.15),
            BuildingKind::Workbench => Vec3::new(1.8, 1.0, 1.0),
            BuildingKind::Chest => Vec3::new(0.9, 0.7, 0.6),
            BuildingKind::Bed => Vec3::new(2.0, 0.5, 1.0),
        }
    }

    pub fn collider_radius(&self) -> f32 {
        let fp = self.footprint();
        fp.x.max(fp.z) * 0.5
    }

    pub fn snap_grid(&self) -> f32 {
        if self.is_modular() { 2.0 } else { 0.0 }
    }
}

// ==================== КОМПОНЕНТЫ ====================

#[derive(Component)]
pub struct Building {
    pub kind: BuildingKind,
}

#[derive(Component)]
struct BuildMenuRoot;

#[derive(Component, Clone, Copy)]
struct BuildButton(BuildingKind);

#[derive(Component)]
struct BuildButtonLabel(BuildingKind);

#[derive(Component)]
struct BuildPreviewGhost;

#[derive(Component)]
struct BuildPreviewBox;

#[derive(Component)]
struct BuildHintRoot;

#[derive(Component)]
struct BuildHintText;

// ==================== РЕСУРСЫ ====================

#[derive(Resource, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuildingUiOpen(pub bool);

#[derive(Resource, Clone, Copy, Default)]
pub struct BuildPreview {
    pub kind: Option<BuildingKind>,
    pub valid: bool,
    pub affordable: bool,
}

#[derive(Resource)]
pub(crate) struct BuildingAssets {
    pub(crate) cube: Handle<Mesh>,
    pub(crate) log_mat: Handle<StandardMaterial>,
    pub(crate) stone_mat: Handle<StandardMaterial>,
    pub(crate) grass_mat: Handle<StandardMaterial>,
    pub(crate) branch_mat: Handle<StandardMaterial>,
    pub(crate) plank_mat: Handle<StandardMaterial>,
    pub(crate) cloth_mat: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct BuildPreviewMaterials {
    valid: Handle<StandardMaterial>,
    invalid: Handle<StandardMaterial>,
}

// ==================== ТЮНИНГ ====================

const GRID_SIZE: f32 = 2.0;
const PREVIEW_DISTANCE: f32 = 7.0;
const MAX_SLOPE_DIFF: f32 = 1.5;

// ==================== ПАЛИТРА UI ====================

const GLASS: Color = Color::srgba(0.06, 0.05, 0.03, 0.92);
const GLASS_BORDER: Color = Color::srgba(1.0, 0.75, 0.35, 0.55);
const AMBER: Color = Color::srgb(1.0, 0.76, 0.30);
const AMBER_DIM: Color = Color::srgba(1.0, 0.76, 0.30, 0.60);
const TEXT_MAIN: Color = Color::srgb(0.94, 0.92, 0.86);
const TEXT_DIM: Color = Color::srgba(0.76, 0.72, 0.66, 0.85);
const BTN_IDLE: Color = Color::srgba(0.08, 0.07, 0.05, 0.85);
const BTN_HOVER: Color = Color::srgba(0.22, 0.16, 0.08, 0.95);
const BTN_PRESSED: Color = Color::srgba(0.38, 0.26, 0.10, 1.0);
const BTN_DISABLED: Color = Color::srgba(0.08, 0.08, 0.08, 0.55);
const OK_COLOR: Color = Color::srgb(0.60, 0.90, 0.55);
const NO_COLOR: Color = Color::srgb(0.92, 0.38, 0.30);

#[inline]
fn c3(v: Vec3) -> Color {
    Color::srgb(v.x, v.y, v.z)
}

#[inline]
fn c4(v: (f32, f32, f32, f32)) -> Color {
    Color::srgba(v.0, v.1, v.2, v.3)
}

// ==================== SETUP: АССЕТЫ ====================

fn setup_building_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));

    let log_mat = materials.add(StandardMaterial {
        base_color: c3(bpal::LOG),
        perceptual_roughness: 0.90,
        ..default()
    });
    let stone_mat = materials.add(StandardMaterial {
        base_color: c3(bpal::STONE),
        perceptual_roughness: 0.94,
        ..default()
    });
    let grass_mat = materials.add(StandardMaterial {
        base_color: c3(bpal::GRASS),
        perceptual_roughness: 1.0,
        ..default()
    });
    let branch_mat = materials.add(StandardMaterial {
        base_color: c3(bpal::BRANCH),
        perceptual_roughness: 0.95,
        ..default()
    });
    let plank_mat = materials.add(StandardMaterial {
        base_color: c3(bpal::PLANK),
        perceptual_roughness: 0.85,
        ..default()
    });
    let cloth_mat = materials.add(StandardMaterial {
        base_color: c3(bpal::CLOTH),
        perceptual_roughness: 1.0,
        ..default()
    });

    commands.insert_resource(BuildingAssets {
        cube,
        log_mat,
        stone_mat,
        grass_mat,
        branch_mat,
        plank_mat,
        cloth_mat,
    });
}

fn setup_preview_materials(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let valid = materials.add(StandardMaterial {
        base_color: c4(bpal::PREVIEW_VALID),
        emissive: LinearRgba::new(0.08, 0.30, 0.10, 1.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    let invalid = materials.add(StandardMaterial {
        base_color: c4(bpal::PREVIEW_INVALID),
        emissive: LinearRgba::new(0.32, 0.06, 0.06, 1.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(BuildPreviewMaterials { valid, invalid });
}

// ==================== SETUP: МЕНЮ ====================

fn setup_build_menu(mut commands: Commands, server: Res<AssetServer>) {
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
            BuildMenuRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(20.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    min_width: Val::Px(520.0),
                    max_height: Val::Px(680.0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("◤  СТРОИТЕЛЬСТВО"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(24.0),
                        ..default()
                    },
                    TextColor(AMBER),
                ));
                panel.spawn((
                    Text::new("Нажми B — закрыть · клик — превью · ЛКМ поставить · ПКМ отмена"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                ));
                panel.spawn(Node {
                    height: Val::Px(4.0),
                    ..default()
                });

                panel.spawn((
                    Text::new("─── ЖИЛЬЁ ───"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                ));
                for kind in [
                    BuildingKind::Simple,
                    BuildingKind::Medium,
                    BuildingKind::Insulated,
                    BuildingKind::Excellent,
                ] {
                    spawn_menu_button(panel, &font, kind);
                }

                panel.spawn(Node {
                    height: Val::Px(6.0),
                    ..default()
                });

                panel.spawn((
                    Text::new("─── МОДУЛИ (по сетке 2 м) ───"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                ));
                for kind in [
                    BuildingKind::Wall,
                    BuildingKind::Floor,
                    BuildingKind::Roof,
                    BuildingKind::Door,
                    BuildingKind::Fence,
                ] {
                    spawn_menu_button(panel, &font, kind);
                }

                panel.spawn(Node {
                    height: Val::Px(6.0),
                    ..default()
                });

                panel.spawn((
                    Text::new("─── МЕБЕЛЬ / СТАНЦИИ ───"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                ));
                for kind in [
                    BuildingKind::Workbench,
                    BuildingKind::Chest,
                    BuildingKind::Bed,
                ] {
                    spawn_menu_button(panel, &font, kind);
                }
            });
        });
}

fn spawn_menu_button(parent: &mut ChildSpawnerCommands, font: &Handle<Font>, kind: BuildingKind) {
    parent
        .spawn((
            Button,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                width: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(BTN_IDLE),
            BorderColor::all(GLASS_BORDER),
            BuildButton(kind),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(kind.name()),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(TEXT_MAIN),
            ));
            b.spawn((
                Text::new(format!("{}  ·  {}", kind.description(), kind.cost_string())),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(TEXT_DIM),
                BuildButtonLabel(kind),
            ));
        });
}

// ==================== SETUP: HUD-ПОДСКАЗКА ====================

fn setup_build_hint(mut commands: Commands, server: Res<AssetServer>) {
    let font = server.load("fonts/font.ttf");

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(60.0),
                left: Val::Percent(50.0),
                margin: UiRect {
                    left: Val::Px(-320.0),
                    ..default()
                },
                padding: UiRect::new(Val::Px(18.0), Val::Px(18.0), Val::Px(10.0), Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                min_width: Val::Px(640.0),
                ..default()
            },
            BackgroundColor(GLASS),
            BorderColor::all(GLASS_BORDER),
            Visibility::Hidden,
            BuildHintRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Text::new(""),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(AMBER),
                BuildHintText,
            ));
            p.spawn((
                Text::new("ЛКМ — поставить · ПКМ или Esc — отмена · Shift — доворот"),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(TEXT_DIM),
            ));
        });
}

// ==================== TOGGLE МЕНЮ ====================

fn toggle_build_menu(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    inv_open: Res<InventoryUiOpen>,
    mut open: ResMut<BuildingUiOpen>,
    mut preview: ResMut<BuildPreview>,
    mut q: Query<&mut Visibility, With<BuildMenuRoot>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::KeyB) {
        return;
    }
    if *state.get() != GameState::Playing {
        return;
    }
    if !open.0 && inv_open.0 {
        return;
    }

    if preview.kind.is_some() {
        preview.kind = None;
        info!(target: "ip::build", "Превью отменено (B)");
        return;
    }

    open.0 = !open.0;
    info!(
        target: "ip::build",
        "Меню строительства: {}",
        if open.0 { "ОТКРЫТО" } else { "ЗАКРЫТО" },
    );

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

// ==================== КЛИК ПО КНОПКЕ → PREVIEW ====================

fn build_menu_interaction(
    mut q: Query<
        (
            &BuildButton,
            &mut BackgroundColor,
            Has<Pressed>,
            Has<Hovered>,
        ),
        (Changed<Pressed>, With<Button>),
    >,
    inv: Res<Inventory>,
    mut open: ResMut<BuildingUiOpen>,
    mut preview: ResMut<BuildPreview>,
    mut menu_vis: Query<&mut Visibility, With<BuildMenuRoot>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    for (btn, mut color, pressed, hovered) in &mut q {
        let affordable = inv.has_all(btn.0.cost());
        if pressed {
            *color = BackgroundColor(BTN_PRESSED);
            if !affordable {
                continue;
            }

            preview.kind = Some(btn.0);
            preview.valid = false;
            preview.affordable = true;
            open.0 = false;

            if let Ok(mut vis) = menu_vis.single_mut() {
                *vis = Visibility::Hidden;
            }
            if let Ok(mut cur) = cursor.single_mut() {
                cur.grab_mode = CursorGrabMode::Locked;
                cur.visible = false;
            }
            info!(
                target: "ip::build",
                "Превью: {} (ЛКМ поставить, ПКМ отмена)",
                btn.0.name(),
            );
        } else if hovered {
            *color = if affordable {
                BackgroundColor(BTN_HOVER)
            } else {
                BackgroundColor(BTN_DISABLED)
            };
        } else {
            *color = if affordable {
                BackgroundColor(BTN_IDLE)
            } else {
                BackgroundColor(BTN_DISABLED)
            };
        }
    }
}

fn update_build_labels(
    inv: Res<Inventory>,
    mut q: Query<(&BuildButtonLabel, &mut Text, &mut TextColor)>,
) {
    for (label, mut text, mut color) in &mut q {
        let have = inv.has_all(label.0.cost());
        let mark = if have { "✓" } else { "✗" };
        **text = format!(
            "{mark}  {}  ·  {}",
            label.0.description(),
            label.0.cost_string(),
        );
        color.0 = if have { OK_COLOR } else { NO_COLOR };
    }
}

// ==================== GHOST ====================

fn spawn_preview_ghost(
    commands: &mut Commands,
    assets: &BuildingAssets,
    mats: &BuildPreviewMaterials,
) {
    commands
        .spawn((
            Transform::default(),
            Visibility::Inherited,
            BuildPreviewGhost,
            Name::new("BuildPreviewGhost"),
        ))
        .with_children(|p| {
            p.spawn((
                Mesh3d(assets.cube.clone()),
                MeshMaterial3d(mats.valid.clone()),
                Transform::from_xyz(0.0, 0.5, 0.0),
                BuildPreviewBox,
            ));
        });
}

// ==================== PREVIEW ====================

#[allow(clippy::too_many_arguments)]
fn update_build_preview(
    mut commands: Commands,
    mut preview: ResMut<BuildPreview>,
    assets: Res<BuildingAssets>,
    mats: Res<BuildPreviewMaterials>,
    inv: Res<Inventory>,
    player_q: Query<(&Transform, &Player), (Without<BuildPreviewGhost>, Without<BuildPreviewBox>)>,
    buildings_q: Query<
        (&Transform, &Building),
        (Without<BuildPreviewGhost>, Without<BuildPreviewBox>),
    >,
    mut ghost_q: Query<
        (Entity, &mut Transform),
        (
            With<BuildPreviewGhost>,
            Without<Player>,
            Without<Building>,
            Without<BuildPreviewBox>,
        ),
    >,
    mut box_q: Query<
        (&mut Transform, &mut MeshMaterial3d<StandardMaterial>),
        (
            With<BuildPreviewBox>,
            Without<Player>,
            Without<Building>,
            Without<BuildPreviewGhost>,
        ),
    >,
    map: Res<WorldMap>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut extra_yaw: Local<f32>,
) {
    let kind = preview.kind;

    if kind.is_none() {
        *extra_yaw = 0.0;
        if !ghost_q.is_empty() {
            for (e, _) in ghost_q.iter_mut() {
                let _ = commands.entity(e).try_despawn();
            }
        }
        return;
    }
    let kind = kind.unwrap();

    if ghost_q.is_empty() {
        spawn_preview_ghost(&mut commands, &assets, &mats);
        return;
    }

    let Ok((pt, player)) = player_q.single() else {
        return;
    };
    let Ok((_ghost_e, mut gt)) = ghost_q.single_mut() else {
        return;
    };

    if keyboard.just_pressed(KeyCode::ShiftLeft) {
        *extra_yaw += 0.5 * std::f32::consts::FRAC_PI_2;
    } else if keyboard.just_pressed(KeyCode::ShiftRight) {
        *extra_yaw -= 0.5 * std::f32::consts::FRAC_PI_2;
    }

    let forward = Vec3::new(player.yaw.sin(), 0.0, -player.yaw.cos());
    let mut pos = pt.translation + forward * PREVIEW_DISTANCE;

    pos.x = (pos.x / GRID_SIZE).round() * GRID_SIZE;
    pos.z = (pos.z / GRID_SIZE).round() * GRID_SIZE;
    let ground = map.sample(pos.x, pos.z);
    pos.y = ground.elevation;

    gt.translation = pos;
    gt.rotation = Quat::from_rotation_y(player.yaw + *extra_yaw);

    let water_ok = !ground.has_water();

    let slope_ok = {
        let fp = kind.footprint();
        let d = fp.x.max(fp.z) * 0.5;
        let h0 = ground.elevation;
        let h1 = map.sample(pos.x + d, pos.z).elevation;
        let h2 = map.sample(pos.x - d, pos.z).elevation;
        let h3 = map.sample(pos.x, pos.z + d).elevation;
        let h4 = map.sample(pos.x, pos.z - d).elevation;
        let max_d = (h1 - h0)
            .abs()
            .max((h2 - h0).abs())
            .max((h3 - h0).abs())
            .max((h4 - h0).abs());
        max_d <= MAX_SLOPE_DIFF
    };

    let overlap_ok = if kind.is_modular() {
        true
    } else {
        let r = kind.collider_radius();
        !buildings_q
            .iter()
            .filter(|(_, b)| !b.kind.is_modular())
            .any(|(t, _)| t.translation.distance(pos) < r + 2.0)
    };

    let affordable = inv.has_all(kind.cost());

    preview.valid = water_ok && slope_ok && overlap_ok;
    preview.affordable = affordable;

    let fp = kind.footprint();
    for (mut bt, mut bmat) in &mut box_q {
        bt.translation = Vec3::new(0.0, fp.y * 0.5, 0.0);
        bt.scale = fp;
        bmat.0 = if preview.valid {
            mats.valid.clone()
        } else {
            mats.invalid.clone()
        };
    }
}

// ==================== ПОДТВЕРЖДЕНИЕ / ОТМЕНА ====================

#[allow(clippy::too_many_arguments)]
fn confirm_build(
    mouse: Res<ButtonInput<MouseButton>>,
    mut inv: ResMut<Inventory>,
    mut preview: ResMut<BuildPreview>,
    assets: Res<BuildingAssets>,
    mut commands: Commands,
    ghost_q: Query<(Entity, &Transform), With<BuildPreviewGhost>>,
) {
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(kind) = preview.kind else { return };
    if !preview.valid || !preview.affordable {
        return;
    }
    let Ok((ge, gt)) = ghost_q.single() else {
        return;
    };

    let pos = gt.translation;
    let yaw = gt.rotation.to_euler(EulerRot::YXZ).0;

    if !inv.try_consume(kind.cost()) {
        return;
    }

    spawn_building(&mut commands, &assets, kind, pos, yaw);

    info!(
        target: "ip::build",
        "Построено: {} в ({:.0}, {:.0})",
        kind.name(), pos.x, pos.z,
    );

    let _ = commands.entity(ge).try_despawn();
    preview.kind = None;
    preview.valid = false;
}

fn cancel_build(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut preview: ResMut<BuildPreview>,
    mut commands: Commands,
    ghost_q: Query<Entity, With<BuildPreviewGhost>>,
) {
    if *state.get() != GameState::Playing {
        return;
    }
    let cancel = mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::Escape);
    if !cancel {
        return;
    }
    if preview.kind.is_none() {
        return;
    }
    for e in &ghost_q {
        let _ = commands.entity(e).try_despawn();
    }
    preview.kind = None;
    preview.valid = false;
    info!(target: "ip::build", "Превью отменено");
}

// ==================== HUD-ПОДСКАЗКА ====================

fn update_build_hint(
    preview: Res<BuildPreview>,
    inv: Res<Inventory>,
    mut root_q: Query<&mut Visibility, With<BuildHintRoot>>,
    mut text_q: Query<&mut Text, With<BuildHintText>>,
    mut text_color_q: Query<&mut TextColor, With<BuildHintText>>,
) {
    let Ok(mut vis) = root_q.single_mut() else {
        return;
    };
    let Some(kind) = preview.kind else {
        *vis = Visibility::Hidden;
        return;
    };
    *vis = Visibility::Visible;

    let status = if !preview.valid {
        "✗ Нет места (вода или уклон)".to_string()
    } else if !preview.affordable {
        let missing: Vec<String> = kind
            .cost()
            .iter()
            .filter(|(k, n)| inv.get(*k) < *n)
            .map(|(k, n)| format!("{} {}", n - inv.get(*k), k.short().to_lowercase()))
            .collect();
        format!("✗ Не хватает: {}", missing.join(", "))
    } else {
        "✓ Готово — жми ЛКМ".to_string()
    };

    if let Ok(mut t) = text_q.single_mut() {
        **t = format!(
            "{}   ·   {}   ·   {}",
            kind.name(),
            kind.cost_string(),
            status,
        );
    }
    if let Ok(mut c) = text_color_q.single_mut() {
        c.0 = if preview.valid && preview.affordable {
            OK_COLOR
        } else {
            NO_COLOR
        };
    }
}

// ==================== SPAWN ====================

pub(crate) fn spawn_building(
    commands: &mut Commands,
    assets: &BuildingAssets,
    kind: BuildingKind,
    pos: Vec3,
    yaw: f32,
) {
    let root = commands
        .spawn((
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            Building { kind },
            Name::new(kind.name()),
        ))
        .id();

    if kind == BuildingKind::Workbench {
        commands.entity(root).insert(WorkbenchTag);
    }

    match kind {
        BuildingKind::Simple => build_simple(commands, assets, root),
        BuildingKind::Medium => build_medium(commands, assets, root),
        BuildingKind::Insulated => build_insulated(commands, assets, root),
        BuildingKind::Excellent => build_excellent(commands, assets, root),
        BuildingKind::Wall => build_wall(commands, assets, root),
        BuildingKind::Floor => build_floor(commands, assets, root),
        BuildingKind::Roof => build_roof(commands, assets, root),
        BuildingKind::Door => build_door(commands, assets, root),
        BuildingKind::Fence => build_fence(commands, assets, root),
        BuildingKind::Workbench => build_workbench(commands, assets, root),
        BuildingKind::Chest => build_chest(commands, assets, root),
        BuildingKind::Bed => build_bed(commands, assets, root),
    }
}

fn add_block(
    parent: &mut ChildSpawnerCommands,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    x: f32,
    y: f32,
    z: f32,
    w: f32,
    h: f32,
    d: f32,
) {
    parent.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        Transform::from_xyz(x, y, z).with_scale(Vec3::new(w, h, d)),
    ));
}

// ---- Большие здания ----

fn build_simple(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, l, 0.0, 1.25, 2.0, 4.0, 2.5, 0.2);
        add_block(c, m, l, -2.0, 1.25, 0.0, 0.2, 2.5, 4.0);
        add_block(c, m, l, 2.0, 1.25, 0.0, 0.2, 2.5, 4.0);
        add_block(c, m, l, -1.4, 1.25, -2.0, 1.2, 2.5, 0.2);
        add_block(c, m, l, 1.4, 1.25, -2.0, 1.2, 2.5, 0.2);
        add_block(c, m, l, 0.0, 2.25, -2.0, 1.6, 0.5, 0.2);
        add_block(c, m, l, 0.0, 2.7, 0.0, 4.6, 0.2, 4.6);
    });
}

fn build_medium(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let s = &assets.stone_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, s, 0.0, 0.15, 0.0, 4.6, 0.3, 4.6);
        add_block(c, m, l, 0.0, 1.60, 2.15, 4.3, 2.7, 0.2);
        add_block(c, m, l, -2.15, 1.60, 0.0, 0.2, 2.7, 4.3);
        add_block(c, m, l, 2.15, 1.60, 0.0, 0.2, 2.7, 4.3);
        add_block(c, m, l, -1.5, 1.60, -2.15, 1.3, 2.7, 0.2);
        add_block(c, m, l, 1.5, 1.60, -2.15, 1.3, 2.7, 0.2);
        add_block(c, m, l, 0.0, 2.65, -2.15, 1.7, 0.6, 0.2);
        add_block(c, m, l, 0.0, 3.05, 0.0, 5.0, 0.25, 5.0);
        add_block(c, m, s, 1.6, 3.9, 1.6, 0.5, 2.0, 0.5);
    });
}

fn build_insulated(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let s = &assets.stone_mat;
    let g = &assets.grass_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, s, 0.0, 0.20, 0.0, 5.2, 0.4, 5.2);
        add_block(c, m, l, 0.0, 1.90, 2.4, 4.8, 3.0, 0.2);
        add_block(c, m, l, -2.4, 1.90, 0.0, 0.2, 3.0, 4.8);
        add_block(c, m, l, 2.4, 1.90, 0.0, 0.2, 3.0, 4.8);
        add_block(c, m, l, -1.7, 1.90, -2.4, 1.4, 3.0, 0.2);
        add_block(c, m, l, 1.7, 1.90, -2.4, 1.4, 3.0, 0.2);
        add_block(c, m, l, 0.0, 3.05, -2.4, 1.8, 0.6, 0.2);
        add_block(c, m, l, 0.0, 3.45, 0.0, 5.6, 0.15, 5.6);
        add_block(c, m, g, 0.0, 3.90, 0.0, 6.2, 0.6, 6.2);
        add_block(c, m, s, 1.9, 4.6, 1.9, 0.55, 2.2, 0.55);
        add_block(c, m, s, 1.9, 5.8, 1.9, 0.7, 0.2, 0.7);
    });
}

fn build_excellent(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let s = &assets.stone_mat;
    let g = &assets.grass_mat;
    let b = &assets.branch_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, s, 0.0, 0.25, 0.0, 7.2, 0.5, 7.2);
        add_block(c, m, l, 0.0, 2.50, 3.4, 6.8, 4.5, 0.25);
        add_block(c, m, l, -3.4, 2.50, 0.0, 0.25, 4.5, 6.8);
        add_block(c, m, l, 3.4, 2.50, 0.0, 0.25, 4.5, 6.8);
        add_block(c, m, l, -2.4, 2.50, -3.4, 2.0, 4.5, 0.25);
        add_block(c, m, l, 2.4, 2.50, -3.4, 2.0, 4.5, 0.25);
        add_block(c, m, l, 0.0, 4.25, -3.4, 2.8, 1.0, 0.25);

        for i in 0..3 {
            let z = -2.4 + i as f32 * 2.4;
            add_block(c, m, b, 0.0, 4.80, z, 6.8, 0.18, 0.18);
        }

        add_block(c, m, l, 0.0, 5.05, 0.0, 7.6, 0.20, 7.6);
        add_block(c, m, g, 0.0, 5.45, 0.0, 8.4, 0.6, 8.4);
        add_block(c, m, g, 0.0, 5.95, 0.0, 7.6, 0.4, 7.6);

        add_block(c, m, s, 2.8, 5.4, 2.8, 0.7, 5.0, 0.7);
        add_block(c, m, s, 2.8, 8.05, 2.8, 0.9, 0.25, 0.9);
    });
}

// ---- Модули ----

fn build_wall(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, l, 0.0, 1.25, 0.0, 2.0, 2.5, 0.20);
        for i in 0..5 {
            let y = 0.25 + i as f32 * 0.5;
            add_block(c, m, l, 0.0, y, 0.11, 2.0, 0.10, 0.05);
        }
    });
}

fn build_floor(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let s = &assets.stone_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, s, 0.0, 0.06, 0.0, 2.0, 0.12, 2.0);
    });
}

fn build_roof(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let g = &assets.grass_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, l, 0.0, 0.08, 0.0, 2.4, 0.15, 2.4);
        add_block(c, m, g, 0.0, 0.20, 0.0, 2.3, 0.10, 2.3);
    });
}

fn build_door(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let p = &assets.plank_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, l, -0.65, 1.10, 0.0, 0.10, 2.2, 0.15);
        add_block(c, m, l, 0.65, 1.10, 0.0, 0.10, 2.2, 0.15);
        add_block(c, m, l, 0.0, 2.22, 0.0, 1.4, 0.10, 0.15);
        add_block(c, m, p, 0.0, 1.10, 0.0, 1.2, 2.0, 0.08);
        add_block(c, m, l, 0.45, 1.05, -0.06, 0.08, 0.08, 0.08);
    });
}

fn build_fence(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let b = &assets.branch_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, b, -0.9, 0.55, 0.0, 0.12, 1.1, 0.12);
        add_block(c, m, b, 0.9, 0.55, 0.0, 0.12, 1.1, 0.12);
        add_block(c, m, b, 0.0, 0.75, 0.0, 1.9, 0.08, 0.08);
        add_block(c, m, b, 0.0, 0.35, 0.0, 1.9, 0.08, 0.08);
    });
}

fn build_workbench(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let p = &assets.plank_mat;
    let s = &assets.stone_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, p, 0.0, 0.90, 0.0, 1.8, 0.10, 0.9);
        add_block(c, m, l, -0.80, 0.45, -0.35, 0.12, 0.90, 0.12);
        add_block(c, m, l, 0.80, 0.45, -0.35, 0.12, 0.90, 0.12);
        add_block(c, m, l, -0.80, 0.45, 0.35, 0.12, 0.90, 0.12);
        add_block(c, m, l, 0.80, 0.45, 0.35, 0.12, 0.90, 0.12);
        add_block(c, m, p, 0.0, 0.55, 0.0, 1.7, 0.06, 0.8);
        add_block(c, m, s, 0.55, 1.00, 0.0, 0.12, 0.15, 0.4);
        add_block(c, m, l, -0.55, 1.00, 0.0, 0.10, 0.15, 0.5);
    });
}

fn build_chest(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let p = &assets.plank_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, p, 0.0, 0.30, 0.0, 0.9, 0.6, 0.6);
        add_block(c, m, l, 0.0, 0.62, 0.0, 0.92, 0.10, 0.62);
        add_block(c, m, l, -0.45, 0.30, 0.0, 0.04, 0.62, 0.62);
        add_block(c, m, l, 0.45, 0.30, 0.0, 0.04, 0.62, 0.62);
        add_block(c, m, l, 0.0, 0.40, -0.31, 0.15, 0.15, 0.05);
    });
}

fn build_bed(commands: &mut Commands, assets: &BuildingAssets, root: Entity) {
    let m = &assets.cube;
    let l = &assets.log_mat;
    let c_ = &assets.cloth_mat;
    commands.entity(root).with_children(|c| {
        add_block(c, m, l, 0.0, 0.20, 0.0, 2.0, 0.10, 1.0);
        add_block(c, m, l, -0.9, 0.15, -0.4, 0.10, 0.30, 0.10);
        add_block(c, m, l, 0.9, 0.15, -0.4, 0.10, 0.30, 0.10);
        add_block(c, m, l, -0.9, 0.15, 0.4, 0.10, 0.30, 0.10);
        add_block(c, m, l, 0.9, 0.15, 0.4, 0.10, 0.30, 0.10);
        add_block(c, m, l, -1.0, 0.60, 0.0, 0.10, 0.80, 1.0);
        add_block(c, m, c_, 0.1, 0.35, 0.0, 1.7, 0.20, 0.85);
        add_block(c, m, c_, -0.7, 0.55, 0.0, 0.4, 0.15, 0.6);
    });
}

// ==================== CLEANUP ====================

fn force_close_build_menu(
    mut open: ResMut<BuildingUiOpen>,
    mut preview: ResMut<BuildPreview>,
    mut q: Query<&mut Visibility, With<BuildMenuRoot>>,
) {
    open.0 = false;
    preview.kind = None;
    preview.valid = false;
    if let Ok(mut vis) = q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

// ==================== ПЛАГИН ====================

pub struct BuildingPlugin;

impl Plugin for BuildingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BuildingUiOpen>()
            .init_resource::<BuildPreview>()
            .add_systems(
                Startup,
                (
                    setup_building_assets,
                    setup_preview_materials,
                    setup_build_menu,
                    setup_build_hint,
                ),
            )
            .add_systems(
                Update,
                (
                    toggle_build_menu.run_if(in_state(GameState::Playing)),
                    build_menu_interaction.run_if(in_state(GameState::Playing)),
                    update_build_labels,
                    update_build_preview.run_if(in_state(GameState::Playing)),
                    confirm_build.run_if(in_state(GameState::Playing)),
                    cancel_build,
                    update_build_hint,
                ),
            )
            .add_systems(OnEnter(GameState::MainMenu), force_close_build_menu)
            .add_systems(OnEnter(GameState::Paused), force_close_build_menu);
    }
}
