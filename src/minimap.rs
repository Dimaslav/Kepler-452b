//! Тактическая миникарта: CPU-рендер биомного слоя WorldMap в текстуру.
//!
//! FIX (waypoints): `MinimapState.anchor` и константы `MINIMAP_PANEL` /
//! `MINIMAP_MAP_WORLD` публичны, добавлен ресурс `MinimapMarkersRoot` —
//! UI-контейнер поверх карты, куда `waypoints.rs` складывает маркеры.

use bevy::asset::RenderAssetUsages;
use bevy::math::Rot2;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::ui::UiTransform;

use crate::discovery::DiscoveryMap;
use crate::map_render::{UNEXPLORED_COLOR, discovery_cell_of, map_color};
use crate::player::Player;
use crate::state::GameState;
use crate::world::{SpawnPoint, WorldMap};

// ==================== КОНСТАНТЫ ====================

const RES: usize = 256;
const MAP_WORLD: f32 = 640.0;
const STEP: f32 = MAP_WORLD / RES as f32;
const PANEL: f32 = 220.0;
const REGEN_DIST: f32 = MAP_WORLD * 0.25;
const ROWS_PER_FRAME: usize = 4;
const REGEN_COOLDOWN: f32 = 4.0;
const REGEN_REVISION_STEP: u64 = 6;

/// Публичные константы — используются в `waypoints.rs`.
pub const MINIMAP_PANEL: f32 = PANEL;
pub const MINIMAP_MAP_WORLD: f32 = MAP_WORLD;

// ==================== РЕСУРСЫ ====================

#[derive(Resource)]
struct MinimapImage(Handle<Image>);

#[derive(Resource)]
pub struct MinimapState {
    pub anchor: Vec2,
    gen_row: usize,
    regen_active: bool,
    seen_revision: u64,
}

/// FIX (waypoints): корень для маркеров на миникарте.
/// Спавнится в `setup_minimap`, используется `waypoints.rs`.
#[derive(Resource)]
pub struct MinimapMarkersRoot(pub Entity);

#[derive(Resource, Default)]
struct MarkerState {
    ui_pos: Vec2,
    yaw: f32,
    valid: bool,
}

// ==================== SETUP ====================

#[derive(Component)]
struct PlayerMarker;

fn setup_minimap(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    spawn_point: Res<SpawnPoint>,
) {
    let size = Extent3d {
        width: RES as u32,
        height: RES as u32,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_fill(
        size,
        TextureDimension::D2,
        &[7, 10, 17, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;

    let handle = images.add(image);

    commands.insert_resource(MinimapImage(handle.clone()));

    let px = spawn_point.0.x;
    let pz = spawn_point.0.z;
    let anchor = Vec2::new((px / STEP).round() * STEP, (pz / STEP).round() * STEP);

    commands.insert_resource(MinimapState {
        anchor,
        gen_row: 0,
        regen_active: true,
        seen_revision: 0,
    });

    let mut markers_root_id: Option<Entity> = None;

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(132.0),
                right: Val::Px(12.0),
                width: Val::Px(PANEL),
                height: Val::Px(PANEL),
                border: UiRect::all(Val::Px(2.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(Color::srgba(0.85, 0.90, 1.0, 0.45)),
            BackgroundColor(Color::srgba(0.02, 0.04, 0.08, 0.85)),
            crate::hud::HudRoot,
        ))
        .with_children(|panel| {
            // Image-слой — сама карта.
            panel.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(-((RES as f32 - PANEL) / 2.0)),
                    top: Val::Px(-((RES as f32 - PANEL) / 2.0)),
                    width: Val::Px(RES as f32),
                    height: Val::Px(RES as f32),
                    ..default()
                },
                ImageNode::new(handle),
            ));

            // Маркер игрока (треугольник).
            panel
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(PANEL / 2.0 - 8.0),
                        top: Val::Px(PANEL / 2.0 - 8.0),
                        width: Val::Px(16.0),
                        height: Val::Px(16.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    UiTransform::default(),
                    PlayerMarker,
                ))
                .with_children(|m| {
                    m.spawn((
                        Text::new("▲"),
                        TextFont {
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(Color::srgb(1.0, 0.25, 0.2)),
                    ));
                });

            // Метка «Север».
            panel.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(3.0),
                    left: Val::Px(6.0),
                    ..default()
                },
                Text::new("С"),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.9)),
            ));

            // NEW: контейнер для waypoint-маркеров.
            let root = panel
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    Name::new("MinimapMarkersRoot"),
                ))
                .id();
            markers_root_id = Some(root);
        });

    if let Some(id) = markers_root_id {
        commands.insert_resource(MinimapMarkersRoot(id));
    }
}

// ==================== РЕГЕНЕРАЦИЯ ====================

fn update_minimap(
    time: Res<Time>,
    mut state: ResMut<MinimapState>,
    image: Res<MinimapImage>,
    mut images: ResMut<Assets<Image>>,
    map: Res<WorldMap>,
    discovery: Res<DiscoveryMap>,
    player_q: Query<&Transform, With<Player>>,
    mut regen_cooldown: Local<f32>,
) {
    let Ok(pt) = player_q.single() else {
        return;
    };
    let px = pt.translation.x;
    let pz = pt.translation.z;

    *regen_cooldown = (*regen_cooldown - time.delta_secs()).max(0.0);

    if !state.regen_active {
        let dx = px - state.anchor.x;
        let dz = pz - state.anchor.y;
        let far = dx * dx + dz * dz > REGEN_DIST * REGEN_DIST;
        let new_cells = discovery.revision > state.seen_revision + REGEN_REVISION_STEP
            && *regen_cooldown <= 0.0;

        if far || new_cells {
            state.anchor = Vec2::new((px / STEP).round() * STEP, (pz / STEP).round() * STEP);
            state.gen_row = 0;
            state.regen_active = true;
            *regen_cooldown = REGEN_COOLDOWN;
        } else {
            return;
        }
    }

    let Some(mut img) = images.get_mut(&image.0) else {
        state.regen_active = false;
        return;
    };
    let Some(data) = img.data.as_mut() else {
        state.regen_active = false;
        return;
    };
    let end_row = (state.gen_row + ROWS_PER_FRAME).min(RES);
    let half = MAP_WORLD * 0.5;

    for row in state.gen_row..end_row {
        let wz = state.anchor.y - half + (row as f32 + 0.5) * STEP;
        for col in 0..RES {
            let wx = state.anchor.x - half + (col as f32 + 0.5) * STEP;
            let i = (row * RES + col) * 4;

            let cell = discovery_cell_of(wx, wz);
            if !discovery.is_explored(cell) {
                data[i] = UNEXPLORED_COLOR[0];
                data[i + 1] = UNEXPLORED_COLOR[1];
                data[i + 2] = UNEXPLORED_COLOR[2];
                data[i + 3] = UNEXPLORED_COLOR[3];
                continue;
            }

            let s = map.sample(wx, wz);
            let color = map_color(&s);
            data[i] = color[0];
            data[i + 1] = color[1];
            data[i + 2] = color[2];
            data[i + 3] = color[3];
        }
    }
    state.gen_row = end_row;
    if state.gen_row >= RES {
        state.regen_active = false;
        state.seen_revision = discovery.revision;
    }
}

// ==================== МАРКЕР ИГРОКА ====================

fn read_player_marker(
    player_q: Query<(&Transform, &Player), With<Player>>,
    state: Res<MinimapState>,
    mut marker: ResMut<MarkerState>,
) {
    let Ok((pt, player)) = player_q.single() else {
        marker.valid = false;
        return;
    };

    let offset_x = pt.translation.x - state.anchor.x;
    let offset_z = pt.translation.z - state.anchor.y;
    let map_px = offset_x / STEP + RES as f32 / 2.0;
    let map_py = offset_z / STEP + RES as f32 / 2.0;
    let tex_offset = (RES as f32 - PANEL) / 2.0;

    marker.ui_pos = Vec2::new(map_px - tex_offset - 8.0, map_py - tex_offset - 8.0);
    marker.yaw = player.yaw;
    marker.valid = true;
}

fn apply_player_marker(
    marker: Res<MarkerState>,
    mut marker_q: Query<(&mut Node, &mut UiTransform), With<PlayerMarker>>,
) {
    if !marker.valid {
        return;
    }
    let Ok((mut node, mut ui)) = marker_q.single_mut() else {
        return;
    };

    node.left = Val::Px(marker.ui_pos.x);
    node.top = Val::Px(marker.ui_pos.y);
    ui.rotation = Rot2::radians(-marker.yaw);
}

// ==================== ПЛАГИН ====================

pub struct MinimapPlugin;

impl Plugin for MinimapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MarkerState>()
            .add_systems(Startup, setup_minimap)
            .add_systems(
                Update,
                (update_minimap, read_player_marker, apply_player_marker)
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
