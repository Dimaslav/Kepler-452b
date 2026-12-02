//! Плагин мира: генерация сида, менеджмент чанков.

use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::mesh::Indices;
use bevy::render::render_resource::{Face, PrimitiveTopology};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::camera::CameraOrderSet;
use crate::graphics::palette::terrain as tpal;
use crate::player::Player;
use crate::state::GameState;
use crate::util::smoothstep;
use crate::vegetation::ForestNoise;
use crate::water::{WaterMaterial, build_water_mesh_shared};

mod biome;
pub mod hydro;
pub mod terrain;
pub(crate) mod world_map;

pub use biome::Biome;
pub use world_map::{
    SEA_LEVEL, Sample, WORLD_WATER_EPS, WORLDGEN_VERSION, WaterKind, WorldMap, WorldSeed,
    split_seed,
};

// ==================== SPAWN POINT ====================

#[derive(Resource)]
pub struct SpawnPoint(pub Vec3);

impl Default for SpawnPoint {
    fn default() -> Self {
        Self(Vec3::ZERO)
    }
}

#[derive(Resource, Default)]
pub struct WorldLoadRequest(pub Option<u64>);

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorldInitSet;

// ==================== SEED ====================

fn random_seed() -> u64 {
    if let Ok(s) = std::env::var("IP_SEED") {
        let s = s.trim();
        let parsed = if let Some(hex) = s.strip_prefix("0x") {
            u64::from_str_radix(hex, 16).ok()
        } else {
            u64::from_str_radix(s, 16)
                .ok()
                .or_else(|| s.parse::<u64>().ok())
        };
        if let Some(v) = parsed {
            info!(target: "ip::world", "IP_SEED override: 0x{:016X}", v);
            return v;
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let pid = std::process::id() as u64;
    let mixed = nanos ^ pid.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mut x = mixed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[derive(Resource, Default)]
pub struct WorldDirty(pub bool);

fn regenerate_world_with_seed(world: &mut World, seed: u64) {
    crate::vegetation_shapes::set_world_hash_salt(seed as u32);

    let map = WorldMap::from_seed(seed);
    let spawn = map.find_spawn();
    let forest = ForestNoise::from_seed(seed);

    world.insert_resource(WorldSeed(seed));
    world.insert_resource(map);
    world.insert_resource(SpawnPoint(spawn));
    world.insert_resource(forest);

    info!(
        target: "ip::world",
        "═══ МИР ═══ seed={} (0x{:016X}) worldgen=v{} spawn=({:.0},{:.0},{:.0})",
        seed, seed, WORLDGEN_VERSION, spawn.x, spawn.y, spawn.z,
    );
}

fn regenerate_world(world: &mut World) -> u64 {
    let seed = random_seed();
    regenerate_world_with_seed(world, seed);
    seed
}

fn setup_world(world: &mut World) {
    regenerate_world(world);
}

fn on_enter_main_menu(
    mut commands: Commands,
    mut dirty: ResMut<WorldDirty>,
    mut terrain_state: ResMut<TerrainState>,
    mut far_state: ResMut<FarState>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    dirty.0 = true;
    for (_, ch) in terrain_state.loaded.drain() {
        let _ = commands.entity(ch.terrain).try_despawn();
        meshes.remove(&ch.terrain_mesh);
        if let Some((we, wh)) = ch.water {
            let _ = commands.entity(we).try_despawn();
            meshes.remove(&wh);
        }
    }
    for (_, (e, m)) in far_state.loaded.drain() {
        let _ = commands.entity(e).try_despawn();
        meshes.remove(&m);
    }
}

fn on_enter_playing(world: &mut World) {
    let forced_seed = world
        .get_resource_mut::<WorldLoadRequest>()
        .and_then(|mut req| req.0.take());

    if let Some(seed) = forced_seed {
        if let Some(mut d) = world.get_resource_mut::<WorldDirty>() {
            d.0 = false;
        }
        regenerate_world_with_seed(world, seed);
        return;
    }

    let dirty = world
        .get_resource_mut::<WorldDirty>()
        .map(|mut d| {
            let v = d.0;
            d.0 = false;
            v
        })
        .unwrap_or(true);

    let already_has_map = world.get_resource::<WorldMap>().is_some();
    if !dirty && already_has_map {
        return;
    }
    regenerate_world(world);
}

// ==================== TERRAIN CHUNKS ====================

const CHUNK_SIZE: f32 = 48.0;
const TERRAIN_VIEW: i32 = 12;
const TERRAIN_UNLOAD: i32 = 14;
const MAX_CHUNKS_PER_FRAME: usize = 1;
const LOD_GRID: [usize; 3] = [64, 32, 16];
const LOD_THRESH: [i32; 2] = [4, 8];
const TERRAIN_TEX_TILE: f32 = 8.0;

const NEAR_REACH: f32 = TERRAIN_VIEW as f32 * CHUNK_SIZE;

const FAR_TILE: f32 = 384.0;
const FAR_GRID: usize = 32;
const FAR_VIEW: i32 = 8;
const FAR_UNLOAD: i32 = 9;
const MAX_FAR_PER_FRAME: usize = 1;

const WET: f32 = WORLD_WATER_EPS;

#[derive(Component)]
#[allow(dead_code)]
struct TerrainChunk {
    coord: IVec2,
}

#[derive(Component)]
#[allow(dead_code)]
struct FarChunk {
    coord: IVec2,
}

#[derive(Clone)]
pub(crate) struct ChunkHandles {
    terrain: Entity,
    terrain_mesh: Handle<Mesh>,
    lod: u8,
    water: Option<(Entity, Handle<Mesh>)>,
}

#[derive(Resource, Default)]
struct TerrainState {
    loaded: HashMap<IVec2, ChunkHandles>,
}

#[derive(Resource, Default)]
struct FarState {
    loaded: HashMap<IVec2, (Entity, Handle<Mesh>)>,
}

#[derive(Resource)]
pub(crate) struct TerrainMaterials {
    pub(crate) dry: Handle<StandardMaterial>,
    #[allow(dead_code)]
    pub(crate) wet: Handle<StandardMaterial>,
    pub(crate) base_texture: Handle<Image>,
    pub(crate) far_debug: Handle<StandardMaterial>,
}

// ==================== SAMPLE GRID ====================

struct SampleGrid {
    size: usize,
    grid_size: usize,
    step: f32,
    chunk_origin: Vec2,
    samples: Vec<Sample>,
}

impl SampleGrid {
    fn build(map: &WorldMap, chunk_origin: Vec2, chunk_size: f32, grid_size: usize) -> Self {
        let g = grid_size as i32;
        let size = (g + 3) as usize;
        let step = chunk_size / grid_size as f32;
        let p_origin = Vec2::new(chunk_origin.x - step, chunk_origin.y - step);
        let mut samples = Vec::with_capacity(size * size);
        for j in 0..size {
            for i in 0..size {
                let x = p_origin.x + i as f32 * step;
                let z = p_origin.y + j as f32 * step;
                samples.push(map.sample(x, z));
            }
        }
        Self {
            size,
            grid_size,
            step,
            chunk_origin,
            samples,
        }
    }

    #[inline]
    fn at(&self, i: i32, j: i32) -> &Sample {
        let idx = ((j + 1) as usize) * self.size + ((i + 1) as usize);
        &self.samples[idx]
    }

    #[inline]
    fn world_x(&self, i: i32) -> f32 {
        self.chunk_origin.x + i as f32 * self.step
    }

    #[inline]
    fn world_z(&self, j: i32) -> f32 {
        self.chunk_origin.y + j as f32 * self.step
    }
}

// ==================== SETUP ====================

fn setup_terrain_material(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    // Без base_color_texture — цвет идёт от вершин.
    let base_tex: Handle<Image> = server.load("textures/ground.png");

    let dry = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: None,
        normal_map_texture: None,
        perceptual_roughness: 0.94,
        metallic: 0.0,
        reflectance: 0.03,
        cull_mode: Some(Face::Back),
        ..default()
    });

    let wet = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: None,
        normal_map_texture: None,
        perceptual_roughness: 0.6,
        metallic: 0.0,
        reflectance: 0.06,
        cull_mode: Some(Face::Back),
        ..default()
    });

    let far_debug = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.0, 0.0),
        unlit: true,
        cull_mode: Some(Face::Back),
        ..default()
    });

    commands.insert_resource(TerrainMaterials {
        dry,
        wet,
        base_texture: base_tex,
        far_debug,
    });
}

fn lod_for(distance: i32) -> u8 {
    if distance <= LOD_THRESH[0] {
        0
    } else if distance <= LOD_THRESH[1] {
        1
    } else {
        2
    }
}

// ==================== VERTEX COLOR ====================

#[inline]
fn macro_variation(x: f32, z: f32) -> (f32, f32) {
    let m1 = ((x * 0.021).sin() + (z * 0.018).cos()) * 0.5;
    let m2 = ((x * 0.007).cos() + (z * 0.009).sin() + (x * 0.031 + z * 0.026).sin() * 0.4) * 0.5;
    (m1, m2)
}

#[inline]
fn biome_palette(b: Biome) -> Vec3 {
    match b {
        Biome::Rainforest => tpal::RAINFOREST,
        Biome::Forest => tpal::FOREST,
        Biome::Taiga => tpal::TAIGA,
        Biome::Grassland => tpal::GRASSLAND,
        Biome::Field => tpal::FIELD,
        Biome::Savanna => tpal::SAVANNA,
        Biome::Desert => tpal::DESERT,
        Biome::Canyon => tpal::CANYON,
        Biome::Swamp => tpal::SWAMP,
        Biome::Tundra => tpal::TUNDRA,
        Biome::Mountain => tpal::MOUNTAIN,
        Biome::SnowPeaks => tpal::SNOW_PEAKS,
        Biome::Beach => tpal::BEACH,
        Biome::River | Biome::Lake | Biome::Ocean => tpal::WATERBED,
    }
}

#[allow(clippy::too_many_arguments)]
fn terrain_color(s: &Sample, sea: f32, ny: f32, jitter: f32, macro1: f32, macro2: f32) -> [f32; 4] {
    let e = s.elevation;
    let temp = s.temperature;
    let hard = s.rock_hardness;

    let mut col = biome_palette(s.biome);

    if s.biome == Biome::Canyon {
        let band = (e * 0.22).sin() * 0.5 + 0.5;
        col = tpal::CANYON_DARK.lerp(tpal::CANYON_LIGHT, band);
    }

    col *= 1.0 + macro1 * 0.12;
    let tint = tpal::WARM_TINT.lerp(tpal::COLD_TINT, (macro2 * 0.5 + 0.5).clamp(0.0, 1.0));
    col *= tint;

    // --- Русло ---
    if s.river_channel > 0.01 {
        col = col.lerp(tpal::RIVER_GRAVEL, (s.river_channel * 0.85).min(1.0));
    }
    if s.water_kind == WaterKind::River && s.water_depth > 0.6 {
        let deep_t = smoothstep(0.6, 3.0, s.water_depth);
        col = col.lerp(tpal::RIVER_BED, deep_t * 0.5);
    }
    if s.river_outer_bank > 0.01 {
        let erosion = tpal::RIVER_EROSION.lerp(tpal::RIVER_EROSION_HARD, hard);
        let w = s.river_outer_bank * (0.55 + 0.25 * hard);
        col = col.lerp(erosion, w.min(1.0));
    }
    if s.river_inner_bank > 0.01 {
        let wet = 1.0 - smoothstep(0.55, 0.85, s.moisture);
        col = col.lerp(tpal::RIVER_SAND, s.river_inner_bank * wet * 0.80);
    }
    if s.river_bank > 0.05 {
        col = col.lerp(tpal::RIVER_BANK_WET, s.river_bank * 0.35);
    }

    // --- Скалы от уклона / высоты ---
    let slope_rock = 1.0 - smoothstep(0.45, 0.78, ny);
    let alt_rock = smoothstep(400.0, 900.0, e) * 0.6;
    let hard_rock = slope_rock * (0.45 + 0.55 * hard);
    let rock_factor = hard_rock.max(alt_rock).min(1.0);
    col = col.lerp(tpal::ROCK, rock_factor);

    // --- Снег ---
    let snowline = smoothstep(-2.0, -8.0, temp)
        .max(smoothstep(600.0, 900.0, e) * 0.85 * (1.0 - smoothstep(2.0, 8.0, temp)));
    col = col.lerp(tpal::SNOW, snowline);

    // --- Пляж ---
    let shore = if temp < 3.0 {
        Vec3::new(0.78, 0.74, 0.68)
    } else {
        tpal::BEACH
    };
    let beach = smoothstep(sea + 6.0, sea + 1.0, e) * smoothstep(sea - 3.0, sea, e);
    col = col.lerp(shore, beach);

    // --- Под водой ---
    if e < sea {
        if s.water_kind == WaterKind::Lake {
            col = col.lerp(tpal::LAKE_BED, 0.5);
        } else {
            col = col.lerp(tpal::OCEAN_ABYSS, smoothstep(sea, sea - 60.0, e));
        }
    }

    let j = 1.0 + (jitter - 0.5) * 0.05;
    [col.x * j, col.y * j, col.z * j, 1.0]
}

// ==================== MESH ====================

fn build_heightfield_from_grid(grid: &SampleGrid, coord: IVec2) -> Mesh {
    let sea = SEA_LEVEL;
    let g = grid.grid_size as i32;
    let n = grid.grid_size + 1;
    let step = grid.step;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n * n);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n * n);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * n);

    for j in 0..=g {
        for i in 0..=g {
            let x = grid.world_x(i);
            let z = grid.world_z(j);
            let h = grid.at(i, j).elevation;

            let d = step;
            let hl = grid.at(i - 1, j).elevation;
            let hr = grid.at(i + 1, j).elevation;
            let hd = grid.at(i, j - 1).elevation;
            let hu = grid.at(i, j + 1).elevation;
            let nrm = Vec3::new(hl - hr, 2.0 * d, hd - hu).normalize_or_zero();

            let s = grid.at(i, j);
            positions.push([x, h, z]);
            normals.push([nrm.x, nrm.y, nrm.z]);
            uvs.push([x / TERRAIN_TEX_TILE, z / TERRAIN_TEX_TILE]);

            let jitter = vertex_jitter(i, j, coord);
            let (m1, m2) = macro_variation(x, z);
            colors.push(terrain_color(s, sea, nrm.y, jitter, m1, m2));
        }
    }

    let mut indices: Vec<u32> = Vec::with_capacity(grid.grid_size * grid.grid_size * 6);
    for j in 0..g {
        for i in 0..g {
            let a = (j * n as i32 + i) as u32;
            let b = a + 1;
            let c = a + n as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn build_local_water_mesh_from_grid(grid: &SampleGrid) -> Option<Mesh> {
    let g = grid.grid_size;
    let nn = g + 1;

    let mut depth = vec![0.0f32; nn * nn];
    let mut lvl = vec![0.0f32; nn * nn];
    let mut wx = vec![0.0f32; nn * nn];
    let mut wz = vec![0.0f32; nn * nn];

    let mut has_any = false;
    for j in 0..=g {
        for i in 0..=g {
            let s = grid.at(i as i32, j as i32);
            let idx = j * nn + i;
            wx[idx] = grid.world_x(i as i32);
            wz[idx] = grid.world_z(j as i32);
            if s.has_water() && s.water_kind != WaterKind::Ocean {
                depth[idx] = s.water_depth;
                lvl[idx] = s.water_level;
                has_any = true;
            }
        }
    }
    if !has_any {
        return None;
    }
    build_water_mesh_shared(&depth, &lvl, &wx, &wz, g, WET)
}

fn count_water_kinds_from_grid(grid: &SampleGrid) -> (usize, usize) {
    let mut lakes = 0usize;
    let mut rivers = 0usize;
    const N: i32 = 5;
    let g = grid.grid_size as i32;
    for j in 0..N {
        for i in 0..N {
            let gi = (i * g) / (N - 1);
            let gj = (j * g) / (N - 1);
            let s = grid.at(gi, gj);
            if !s.has_water() {
                continue;
            }
            match s.water_kind {
                WaterKind::Lake => lakes += 1,
                WaterKind::River => rivers += 1,
                _ => {}
            }
        }
    }
    (lakes, rivers)
}

fn vertex_jitter(i: i32, j: i32, coord: IVec2) -> f32 {
    let mut h: u32 = 0xC0FF_EE01;
    h ^= (i as u32).wrapping_mul(0x9E37_79B9);
    h ^= (j as u32).wrapping_mul(0x85EB_CA6B);
    h ^= (coord.x as u32).wrapping_mul(0xC2B2_AE35);
    h ^= (coord.y as u32).wrapping_mul(0x27D4_EB2F);
    h = h.rotate_left(13).wrapping_mul(0x2545_F491);
    (h & 0xFFFF_FFFF) as f32 / 4_294_967_296.0
}

// ==================== CHUNK MANAGERS ====================

fn terrain_chunk_manager(
    mut commands: Commands,
    player_q: Query<&Transform, (With<Player>, Without<TerrainChunk>, Without<FarChunk>)>,
    map: Option<Res<WorldMap>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Option<Res<TerrainMaterials>>,
    water_mat: Res<WaterMaterial>,
    mut state: ResMut<TerrainState>,
) {
    let (Some(map), Some(mats)) = (map, mats) else {
        return;
    };
    let Ok(pt) = player_q.single() else { return };
    let pc = IVec2::new(
        (pt.translation.x / CHUNK_SIZE).floor() as i32,
        (pt.translation.z / CHUNK_SIZE).floor() as i32,
    );

    let entries: Vec<(IVec2, ChunkHandles)> =
        state.loaded.iter().map(|(k, v)| (*k, v.clone())).collect();
    for (coord, ch) in entries {
        let d = (coord.x - pc.x).abs().max((coord.y - pc.y).abs());
        if d > TERRAIN_UNLOAD || (d <= TERRAIN_VIEW && lod_for(d) != ch.lod) {
            state.loaded.remove(&coord);
            let _ = commands.entity(ch.terrain).try_despawn();
            meshes.remove(&ch.terrain_mesh);
            if let Some((we, wh)) = ch.water {
                let _ = commands.entity(we).try_despawn();
                meshes.remove(&wh);
            }
        }
    }

    let mut wanted: Vec<IVec2> = Vec::new();
    for dz in -TERRAIN_VIEW..=TERRAIN_VIEW {
        for dx in -TERRAIN_VIEW..=TERRAIN_VIEW {
            let c = IVec2::new(pc.x + dx, pc.y + dz);
            if !state.loaded.contains_key(&c) {
                wanted.push(c);
            }
        }
    }
    wanted.sort_by_key(|c| (c.x - pc.x).pow(2) + (c.y - pc.y).pow(2));
    wanted.truncate(MAX_CHUNKS_PER_FRAME);

    for coord in wanted {
        let d = (coord.x - pc.x).abs().max((coord.y - pc.y).abs());
        let lod = lod_for(d);
        let grid_size = LOD_GRID[lod as usize];
        let origin = Vec2::new(coord.x as f32 * CHUNK_SIZE, coord.y as f32 * CHUNK_SIZE);

        let grid = SampleGrid::build(&map, origin, CHUNK_SIZE, grid_size);
        let mesh = build_heightfield_from_grid(&grid, coord);
        let handle = meshes.add(mesh);

        let entity = commands
            .spawn((
                Mesh3d(handle.clone()),
                MeshMaterial3d(mats.dry.clone()),
                Transform::default(),
                TerrainChunk { coord },
                NotShadowCaster,
            ))
            .id();

        let water = build_local_water_mesh_from_grid(&grid).map(|wm| {
            let wh = meshes.add(wm);
            let (lakes, rivers) = count_water_kinds_from_grid(&grid);
            let wmat = if lakes > rivers {
                water_mat.lake.clone()
            } else if rivers > lakes {
                water_mat.river.clone()
            } else if lakes + rivers > 0 {
                water_mat.river.clone()
            } else {
                water_mat.handle.clone()
            };
            let we = commands
                .spawn((
                    Mesh3d(wh.clone()),
                    MeshMaterial3d(wmat),
                    Transform::default(),
                    TerrainChunk { coord },
                ))
                .id();
            (we, wh)
        });

        state.loaded.insert(
            coord,
            ChunkHandles {
                terrain: entity,
                terrain_mesh: handle,
                lod,
                water,
            },
        );
    }
}

fn far_chunk_manager(
    mut commands: Commands,
    player_q: Query<&Transform, (With<Player>, Without<TerrainChunk>, Without<FarChunk>)>,
    map: Option<Res<WorldMap>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Option<Res<TerrainMaterials>>,
    mut state: ResMut<FarState>,
) {
    let (Some(map), Some(mats)) = (map, mats) else {
        return;
    };
    let Ok(pt) = player_q.single() else { return };
    let p = pt.translation;
    let pc = IVec2::new(
        (p.x / FAR_TILE).floor() as i32,
        (p.z / FAR_TILE).floor() as i32,
    );

    let tile_half = FAR_TILE * 0.5;
    let overlaps_near = |coord: IVec2| -> bool {
        let cx = (coord.x as f32 + 0.5) * FAR_TILE;
        let cz = (coord.y as f32 + 0.5) * FAR_TILE;
        let tx0 = cx - tile_half;
        let tx1 = cx + tile_half;
        let tz0 = cz - tile_half;
        let tz1 = cz + tile_half;
        let nx0 = p.x - NEAR_REACH;
        let nx1 = p.x + NEAR_REACH;
        let nz0 = p.z - NEAR_REACH;
        let nz1 = p.z + NEAR_REACH;
        tx0 < nx1 && tx1 > nx0 && tz0 < nz1 && tz1 > nz0
    };

    let entries: Vec<(IVec2, Entity, Handle<Mesh>)> = state
        .loaded
        .iter()
        .map(|(k, (e, m))| (*k, *e, m.clone()))
        .collect();
    for (coord, entity, mesh_h) in entries {
        let d = (coord.x - pc.x).abs().max((coord.y - pc.y).abs());
        if d > FAR_UNLOAD || overlaps_near(coord) {
            state.loaded.remove(&coord);
            let _ = commands.entity(entity).try_despawn();
            meshes.remove(&mesh_h);
        }
    }

    let mut wanted: Vec<IVec2> = Vec::new();
    for dz in -FAR_VIEW..=FAR_VIEW {
        for dx in -FAR_VIEW..=FAR_VIEW {
            let c = IVec2::new(pc.x + dx, pc.y + dz);
            if state.loaded.contains_key(&c) {
                continue;
            }
            if overlaps_near(c) {
                continue;
            }
            wanted.push(c);
        }
    }
    wanted.sort_by_key(|c| (c.x - pc.x).pow(2) + (c.y - pc.y).pow(2));
    wanted.truncate(MAX_FAR_PER_FRAME);

    for coord in wanted {
        let origin = Vec2::new(coord.x as f32 * FAR_TILE, coord.y as f32 * FAR_TILE);
        let grid = SampleGrid::build(&map, origin, FAR_TILE, FAR_GRID);
        let mesh = build_heightfield_from_grid(&grid, coord);
        let handle = meshes.add(mesh);

        let entity = commands
            .spawn((
                Mesh3d(handle.clone()),
                MeshMaterial3d(mats.dry.clone()),
                Transform::default(),
                FarChunk { coord },
                NotShadowCaster,
            ))
            .id();
        state.loaded.insert(coord, (entity, handle));
    }
}

// ==================== PLUGIN ====================

fn playing_or_menu(state: Res<State<GameState>>) -> bool {
    matches!(*state.get(), GameState::Playing | GameState::MainMenu)
}

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TerrainState>()
            .init_resource::<FarState>()
            .init_resource::<WorldDirty>()
            .init_resource::<WorldLoadRequest>()
            .add_systems(PreStartup, setup_world)
            .add_systems(Startup, setup_terrain_material)
            .add_systems(OnEnter(GameState::MainMenu), on_enter_main_menu)
            .add_systems(OnEnter(GameState::Playing), on_enter_playing)
            .add_systems(
                Update,
                (terrain_chunk_manager, far_chunk_manager)
                    .chain()
                    .in_set(CameraOrderSet::AfterCameraFollow)
                    .run_if(playing_or_menu),
            );
    }
}
