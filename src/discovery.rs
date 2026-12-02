//! Discovery Map — что игрок ВИДЕЛ, отделено от WorldMap (что существует).
//!
//! NEW (save): dump_cells / restore_cells — сериализация открытых клеток.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::player::Player;
use crate::state::GameState;
use crate::world::WorldMap;

pub const DISCOVERY_CELL: f32 = 64.0;
pub const CELLS_PER_CHUNK: i32 = 32;
const REVEAL_INTERVAL: f32 = 0.2;
const BASE_RADIUS: i32 = 2;
const ALT_RADIUS_3: f32 = 60.0;
const ALT_RADIUS_4: f32 = 150.0;

#[derive(Clone)]
pub struct DiscoveryChunk {
    bits: [u64; 16],
}

impl Default for DiscoveryChunk {
    fn default() -> Self {
        Self { bits: [0u64; 16] }
    }
}

impl DiscoveryChunk {
    #[inline]
    fn get(&self, lx: i32, ly: i32) -> bool {
        let idx = ly * CELLS_PER_CHUNK + lx;
        (self.bits[(idx / 64) as usize] >> (idx % 64)) & 1 == 1
    }
    #[inline]
    fn set(&mut self, lx: i32, ly: i32) {
        let idx = ly * CELLS_PER_CHUNK + lx;
        self.bits[(idx / 64) as usize] |= 1u64 << (idx % 64);
    }
    #[allow(dead_code)]
    pub fn popcount(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }
}

#[derive(Resource, Default)]
pub struct DiscoveryMap {
    chunks: HashMap<IVec2, DiscoveryChunk>,
    pub cells_opened: u64,
    pub revision: u64,
}

impl DiscoveryMap {
    #[inline]
    pub fn cell_of(x: f32, z: f32) -> IVec2 {
        IVec2::new(
            (x / DISCOVERY_CELL).floor() as i32,
            (z / DISCOVERY_CELL).floor() as i32,
        )
    }
    #[inline]
    fn chunk_of_cell(c: IVec2) -> IVec2 {
        IVec2::new(
            c.x.div_euclid(CELLS_PER_CHUNK),
            c.y.div_euclid(CELLS_PER_CHUNK),
        )
    }
    #[inline]
    fn local_of_cell(c: IVec2) -> (i32, i32) {
        (
            c.x.rem_euclid(CELLS_PER_CHUNK),
            c.y.rem_euclid(CELLS_PER_CHUNK),
        )
    }
    pub fn is_explored(&self, cell: IVec2) -> bool {
        let (chunk, local) = (Self::chunk_of_cell(cell), Self::local_of_cell(cell));
        self.chunks
            .get(&chunk)
            .map(|c| c.get(local.0, local.1))
            .unwrap_or(false)
    }
    pub fn reveal(&mut self, cell: IVec2) -> bool {
        let (chunk, local) = (Self::chunk_of_cell(cell), Self::local_of_cell(cell));
        let ch = self.chunks.entry(chunk).or_default();
        if ch.get(local.0, local.1) {
            return false;
        }
        ch.set(local.0, local.1);
        self.cells_opened += 1;
        self.revision += 1;
        true
    }
    fn reveal_radius(&mut self, center: IVec2, radius: i32) -> u64 {
        let mut opened = 0u64;
        let r2 = radius * radius;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx * dx + dy * dy <= r2 {
                    if self.reveal(IVec2::new(center.x + dx, center.y + dy)) {
                        opened += 1;
                    }
                }
            }
        }
        opened
    }

    // === NEW: сериализация для savegame.rs ===

    /// Выгружает все открытые клетки в виде плоского списка [x, y].
    pub fn dump_cells(&self) -> Vec<[i32; 2]> {
        let mut out = Vec::with_capacity(self.cells_opened as usize);
        for (&chunk_coord, ch) in &self.chunks {
            for ly in 0..CELLS_PER_CHUNK {
                for lx in 0..CELLS_PER_CHUNK {
                    if ch.get(lx, ly) {
                        let cell = IVec2::new(
                            chunk_coord.x * CELLS_PER_CHUNK + lx,
                            chunk_coord.y * CELLS_PER_CHUNK + ly,
                        );
                        out.push([cell.x, cell.y]);
                    }
                }
            }
        }
        out
    }

    /// Очищает всё и восстанавливает из списка клеток.
    pub fn restore_cells(&mut self, cells: &[[i32; 2]]) {
        self.chunks.clear();
        self.cells_opened = 0;
        self.revision = 0;
        for &[x, y] in cells {
            self.reveal(IVec2::new(x, y));
        }
    }
}

fn discovery_update(
    time: Res<Time>,
    player_q: Query<&Transform, With<Player>>,
    map: Res<WorldMap>,
    mut discovery: ResMut<DiscoveryMap>,
    mut timer: Local<f32>,
) {
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }
    *timer = REVEAL_INTERVAL;

    let Ok(pt) = player_q.single() else { return };
    let pos = pt.translation;

    let ground = map.sample(pos.x, pos.z).elevation;
    let alt = pos.y - ground;
    let radius = if alt > ALT_RADIUS_4 {
        4
    } else if alt > ALT_RADIUS_3 {
        3
    } else {
        BASE_RADIUS
    };

    let cell = DiscoveryMap::cell_of(pos.x, pos.z);
    let opened = discovery.reveal_radius(cell, radius);

    if opened > 0 {
        debug!(
            target: "ip::discovery",
            "+{} клеток за тик (r={}, cell={:?}, всего {} / revision={})",
            opened, radius, cell,
            discovery.cells_opened, discovery.revision,
        );
    }
    if opened > 64 {
        info!(
            target: "ip::discovery",
            "Открыто +{} клеток (r={}, всего {})",
            opened, radius, discovery.cells_opened,
        );
    }
}

pub struct DiscoveryPlugin;

impl Plugin for DiscoveryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DiscoveryMap>().add_systems(
            Update,
            discovery_update.run_if(in_state(GameState::Playing)),
        );
    }
}
