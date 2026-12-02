//! Флора Kepler-442b — модульный пакет.
//!
//! Слоистая генерация: canopy → understory → shrubs → ground → debris.
//! Каждый слой знает результат предыдущего через CanopyField.

mod canopy;
mod chunk;
mod ecology;
mod moss;
mod presets;
mod props;
mod species;
mod tree;
pub mod tuning;
mod wind;

pub use chunk::ChunkData;
pub(crate) use tree::TreeMeshCache;
pub(crate) use tuning::TreeTuning;
pub use tuning::VegConfig;

use std::collections::HashMap;

use bevy::prelude::*;
use noise::Perlin;

use crate::camera::CameraOrderSet;
use crate::state::GameState;

// ==================== ГЛОБАЛЬНЫЕ КОНСТАНТЫ ====================

pub(super) const CHUNK_SIZE: f32 = 48.0;

// ==================== КОМПОНЕНТЫ ====================

#[derive(Component)]
pub struct VegetationChunk {
    pub coord: IVec2,
}

#[derive(Component)]
pub(super) struct InChunk;

#[derive(Component)]
pub(super) struct CrownRoot;

/// Sway-компонент. `layer` определяет частоту:
///   0 — ствол (медленно), 1 — ветви (средне), 2 — листья (быстро).
#[derive(Component)]
pub struct WindSway {
    pub phase: f32,
    pub strength: f32,
    pub base_yaw: f32,
    pub layer: u8,
}

#[derive(Component)]
pub(super) struct LodCull {
    pub(super) radius: f32,
}

// ==================== РЕСУРСЫ ====================

#[derive(Resource, Default)]
pub struct LoadedChunks {
    pub chunks: HashMap<IVec2, ChunkData>,
}

#[derive(Resource)]
pub struct ForestNoise {
    pub(super) perlin: Perlin,
}

impl ForestNoise {
    pub fn from_seed(seed: u64) -> Self {
        Self {
            perlin: Perlin::new(crate::world::split_seed(seed, 100)),
        }
    }
}

impl Default for ForestNoise {
    fn default() -> Self {
        Self {
            perlin: Perlin::new(1337),
        }
    }
}

#[derive(Resource, Default)]
pub struct Wind {
    pub time: f32,
    pub strength: f32,
}

// ==================== ПЛАГИН ====================

pub struct VegetationPlugin;

impl Plugin for VegetationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TreeTuning>()
            .init_resource::<VegConfig>()
            .init_resource::<LoadedChunks>()
            .init_resource::<Wind>()
            .init_resource::<ForestNoise>()
            .init_resource::<TreeMeshCache>()
            .add_systems(Startup, presets::setup_presets)
            .add_systems(OnEnter(GameState::MainMenu), wind::clear_vegetation_on_menu)
            .add_systems(
                Update,
                (
                    chunk::chunk_manager,
                    tree::tree_lod_swap,
                    wind::update_wind,
                    wind::wind_sway,
                    wind::lod_cull,
                )
                    .chain()
                    .in_set(CameraOrderSet::AfterCameraFollow)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
