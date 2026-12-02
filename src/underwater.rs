//! Подводный режим. Цвета и дистанция — из `graphics::palette`.

use bevy::prelude::*;

use crate::camera::{CameraOrderSet, MainCamera};
use crate::graphics::palette::water as wtr;
use crate::state::GameState;
use crate::world::{WaterKind, WorldMap};

// ==================== РЕСУРС ====================

#[derive(Resource)]
pub struct UnderwaterState {
    pub active: bool,
    pub depth: f32,
    pub lake: bool,
    pub kind: WaterKind,
}

impl Default for UnderwaterState {
    fn default() -> Self {
        Self {
            active: false,
            depth: 0.0,
            lake: false,
            kind: WaterKind::None,
        }
    }
}

fn detect_underwater(
    cam_q: Query<&Transform, With<MainCamera>>,
    map: Res<WorldMap>,
    mut state: ResMut<UnderwaterState>,
) {
    let Ok(cam) = cam_q.single() else {
        *state = UnderwaterState::default();
        return;
    };
    let pos = cam.translation;
    let s = map.sample(pos.x, pos.z);

    if s.has_water() && pos.y < s.water_level {
        state.active = true;
        state.depth = (s.water_level - pos.y).max(0.0);
        state.kind = s.water_kind;
        state.lake = matches!(s.water_kind, WaterKind::Lake);
    } else {
        state.active = false;
        state.depth = 0.0;
        state.lake = false;
        state.kind = WaterKind::None;
    }
}

// ==================== OVERLAY ====================

#[derive(Component)]
struct UnderwaterOverlay;

fn setup_underwater_overlay(mut commands: Commands) {
    commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            position_type: PositionType::Absolute,
            ..default()
        },
        BackgroundColor(Color::NONE),
        UnderwaterOverlay,
        Visibility::Hidden,
    ));
}

fn update_underwater_overlay(
    state: Res<UnderwaterState>,
    mut q: Query<(&mut Visibility, &mut BackgroundColor), With<UnderwaterOverlay>>,
) {
    let Ok((mut vis, mut bg)) = q.single_mut() else {
        return;
    };
    if state.active {
        *vis = Visibility::Visible;
        let d = (state.depth / 12.0).clamp(0.0, 1.0);
        let (r, g, b) = match state.kind {
            WaterKind::Lake => wtr::SHALLOW_LAKE,
            WaterKind::River => wtr::SHALLOW_RIVER,
            WaterKind::Ocean => wtr::SHALLOW_OCEAN,
            _ => wtr::SHALLOW_RIVER,
        };
        bg.0 = Color::srgba(r * (1.0 - d * 0.5), g * (1.0 - d * 0.4), b, 0.22 + d * 0.48);
    } else {
        *vis = Visibility::Hidden;
        bg.0 = Color::NONE;
    }
}

fn force_hide_overlay(
    mut q: Query<(&mut Visibility, &mut BackgroundColor), With<UnderwaterOverlay>>,
    mut state: ResMut<UnderwaterState>,
) {
    state.active = false;
    state.depth = 0.0;
    state.lake = false;
    state.kind = WaterKind::None;
    if let Ok((mut vis, mut bg)) = q.single_mut() {
        *vis = Visibility::Hidden;
        bg.0 = Color::NONE;
    }
}

// ==================== ПЛАГИН ====================

pub struct UnderwaterPlugin;

impl Plugin for UnderwaterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UnderwaterState>()
            .add_systems(Startup, setup_underwater_overlay)
            .add_systems(
                Update,
                (detect_underwater, update_underwater_overlay)
                    .chain()
                    .in_set(CameraOrderSet::AfterCameraFollow)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(OnExit(GameState::Playing), force_hide_overlay)
            .add_systems(OnEnter(GameState::MainMenu), force_hide_overlay)
            .add_systems(OnEnter(GameState::Paused), force_hide_overlay);
    }
}
