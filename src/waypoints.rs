//! Waypoints — пользовательские метки на миникарте.
//!
//! Управление:
//!   * **M** — поставить метку в текущей позиции игрока.
//!   * **N** — удалить последнюю.
//!
//! Отображение — через `MinimapMarkersRoot` из `minimap.rs`.
//! Координаты преобразуются так же, как у маркера игрока:
//! мировой оффсет от anchor → пиксели панели → Val::Px.

use bevy::prelude::*;

use crate::minimap::{MINIMAP_MAP_WORLD, MINIMAP_PANEL, MinimapMarkersRoot, MinimapState};
use crate::player::Player;
use crate::state::GameState;

const MARKER_SIZE: f32 = 10.0;

// ==================== ДАННЫЕ ====================

#[derive(Clone)]
pub struct Waypoint {
    pub pos: Vec3,
    pub label: String,
    pub color: Color,
}

#[derive(Resource, Default)]
pub struct Waypoints {
    pub list: Vec<Waypoint>,
}

#[derive(Component)]
struct WaypointMarker {
    index: usize,
}

// ==================== INPUT ====================

fn waypoint_input(
    keys: Res<ButtonInput<KeyCode>>,
    player_q: Query<&Transform, With<Player>>,
    mut wp: ResMut<Waypoints>,
) {
    let Ok(pt) = player_q.single() else { return };

    if keys.just_pressed(KeyCode::KeyM) {
        let idx = wp.list.len() + 1;
        let palette = [
            Color::srgb(1.0, 0.78, 0.35),  // янтарный
            Color::srgb(0.55, 0.90, 1.0),  // голубой
            Color::srgb(0.85, 0.55, 0.95), // лиловый
            Color::srgb(0.55, 1.0, 0.55),  // зелёный
        ];
        let color = palette[(idx - 1) % palette.len()];
        wp.list.push(Waypoint {
            pos: pt.translation,
            label: format!("Метка {idx}"),
            color,
        });
        info!(
            target: "ip::waypoint",
            "Метка {} в ({:.0}, {:.0})",
            idx, pt.translation.x, pt.translation.z,
        );
    }

    if keys.just_pressed(KeyCode::KeyN) {
        if let Some(removed) = wp.list.pop() {
            info!(target: "ip::waypoint", "Удалена метка «{}»", removed.label);
        }
    }
}

// ==================== REBUILD ====================

/// Пересоздаёт UI-маркеры, когда `Waypoints` изменён.
/// Простой путь: удаляем все старые, спавним заново.
fn rebuild_waypoint_markers(
    wp: Res<Waypoints>,
    root: Option<Res<MinimapMarkersRoot>>,
    markers_q: Query<Entity, With<WaypointMarker>>,
    mut commands: Commands,
) {
    let Some(root) = root else { return };
    if !wp.is_changed() {
        return;
    }

    for e in &markers_q {
        let _ = commands.entity(e).try_despawn();
    }

    for (i, w) in wp.list.iter().enumerate() {
        let color = w.color;
        let root_entity = root.0;
        commands.entity(root_entity).with_children(|p| {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(MARKER_SIZE),
                    height: Val::Px(MARKER_SIZE),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(color),
                BorderColor::all(Color::srgba(0.0, 0.0, 0.0, 0.85)),
                WaypointMarker { index: i },
            ));
        });
    }
}

// ==================== UPDATE POSITIONS ====================

fn update_waypoint_markers(
    wp: Res<Waypoints>,
    state: Res<MinimapState>,
    mut q: Query<(&WaypointMarker, &mut Node)>,
) {
    let scale = MINIMAP_PANEL / MINIMAP_MAP_WORLD;
    let half_panel = MINIMAP_PANEL * 0.5;
    let half_marker = MARKER_SIZE * 0.5;

    for (marker, mut node) in &mut q {
        let Some(w) = wp.list.get(marker.index) else {
            continue;
        };

        let dx = w.pos.x - state.anchor.x;
        let dz = w.pos.z - state.anchor.y;

        let cx = half_panel + dx * scale;
        let cy = half_panel + dz * scale;

        node.left = Val::Px(cx - half_marker);
        node.top = Val::Px(cy - half_marker);
    }
}

// ==================== ПЛАГИН ====================

pub struct WaypointsPlugin;

impl Plugin for WaypointsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Waypoints>().add_systems(
            Update,
            (
                waypoint_input,
                rebuild_waypoint_markers,
                update_waypoint_markers,
            )
                .chain()
                .run_if(in_state(GameState::Playing)),
        );
    }
}
