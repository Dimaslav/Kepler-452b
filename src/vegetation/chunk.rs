use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use noise::NoiseFn;

use crate::player::{Player, SEA_LEVEL, SolidCollider};
use crate::vegetation_shapes::hash2;
use crate::world::{Biome, WorldMap};

use super::canopy::CanopyField;
use super::ecology::{
    biome_factor, dry_land_clearance, grove_value, moisture_forest, pick_species_weighted,
    savanna_tree_factor, slope_at, world_to_chunk,
};
use super::moss::{MossBlade, build_moss_mesh};
use super::presets::VegPresets;
use super::props::{
    spawn_cushion, spawn_fallen_trunk, spawn_fern, spawn_glowbush, spawn_pad, spawn_root_arc,
    spawn_rosette, spawn_stump, spawn_succulent,
};
use super::species::TreeSpecies;
use super::tree::{TreeMeshCache, spawn_tree};
use super::tuning::{ForestProfile, VegConfig};
use super::{CHUNK_SIZE, ForestNoise, InChunk, LoadedChunks, LodCull, VegetationChunk};

// ==================== КОНСТАНТЫ ====================

const VIEW_DISTANCE: i32 = 4;
const UNLOAD_DISTANCE: i32 = 5;
const MAX_CHUNKS_PER_FRAME: usize = 1;

const MOSS_CELL: f32 = 1.75;
const ROSETTE_CELL: f32 = 8.0;
const PAD_CELL: f32 = 6.0;
const FUNGUS_CELL: f32 = 6.0;
const ROCK_CELL: f32 = 8.0;

const MOSS_LOD_DIST: f32 = 90.0;

const FAR_TREE_CELL: f32 = 24.0;
const FAR_TREE_MIN_CHUNKS: i32 = 4;
const FAR_TREE_MAX_CHUNKS: i32 = 4;

// ==================== CHUNK DATA ====================

pub struct ChunkData {
    pub(super) moss_mesh: Option<Handle<Mesh>>,
    pub(super) roots: Vec<Entity>,
    pub(super) is_far: bool,
}

// ==================== FOREST PROFILE PICK ====================

fn pick_profile(_sample_temp: f32, sample_moist: f32, biome: Biome, grove: f32) -> ForestProfile {
    if biome == Biome::Savanna {
        return ForestProfile::savanna();
    }

    if matches!(biome, Biome::Rainforest | Biome::Swamp)
        || (sample_moist > 0.7 && grove > 0.55)
    {
        return ForestProfile::dense();
    }

    if matches!(biome, Biome::Field | Biome::Grassland) || sample_moist < 0.35 {
        return ForestProfile::open();
    }

    ForestProfile::mixed()
}

// ==================== CELL GRID ====================

fn world_cells(origin: Vec3, cell: f32) -> impl Iterator<Item = (i32, i32)> {
    let i0 = (origin.x / cell).floor() as i32;
    let i1 = ((origin.x + CHUNK_SIZE - 0.001) / cell).floor() as i32;
    let j0 = (origin.z / cell).floor() as i32;
    let j1 = ((origin.z + CHUNK_SIZE - 0.001) / cell).floor() as i32;
    (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| (i, j)))
}

#[inline]
fn owner_chunk_of(x: f32, z: f32) -> IVec2 {
    IVec2::new(
        (x / CHUNK_SIZE).floor() as i32,
        (z / CHUNK_SIZE).floor() as i32,
    )
}

fn is_far_ring(coord: IVec2, pc: IVec2) -> bool {
    let ring = (coord.x - pc.x).abs().max((coord.y - pc.y).abs());
    ring >= FAR_TREE_MIN_CHUNKS && ring <= FAR_TREE_MAX_CHUNKS
}

// ==================== MERGE HELPER ====================

/// Копирует геометрию `src` в `mb` с заданным трансформом.
fn append_mesh_to_mb(
    mb: &mut crate::vegetation_shapes::MeshBuilder,
    src: &Mesh,
    pos: Vec3,
    rot: Quat,
    scale: Vec3,
) {
    let positions: Vec<[f32; 3]> = src
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let normals: Vec<[f32; 3]> = src
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(|a| a.as_float3())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let indices: Vec<u32> = match src.indices() {
        Some(bevy::render::mesh::Indices::U32(v)) => v.clone(),
        Some(bevy::render::mesh::Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };

    let base = mb.vertex_count();

    for (i, p) in positions.iter().enumerate() {
        let v = rot * (Vec3::from(*p) * scale) + pos;
        let n = normals
            .get(i)
            .map(|n| {
                let source = Vec3::from(*n);

                let inverse_scale = Vec3::new(
                    if scale.x.abs() > 0.0001 { 1.0 / scale.x } else { 0.0 },
                    if scale.y.abs() > 0.0001 { 1.0 / scale.y } else { 0.0 },
                    if scale.z.abs() > 0.0001 { 1.0 / scale.z } else { 0.0 },
                );

                let nn = (rot * (source * inverse_scale)).normalize_or_zero();
                [nn.x, nn.y, nn.z]
            })
            .unwrap_or([0.0, 1.0, 0.0]);
        mb.push_vertex_public([v.x, v.y, v.z], n, [0.0, 0.0], [1.0, 1.0, 1.0, 1.0]);
    }
    for &idx in &indices {
        mb.push_index_public(idx + base);
    }
}

// ==================== GENERATE CHUNK ====================

#[allow(clippy::too_many_arguments)]
fn generate_chunk(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut TreeMeshCache,
    presets: &VegPresets,
    forest: &ForestNoise,
    cfg: &VegConfig,
    map: &WorldMap,
    coord: IVec2,
    pc: IVec2,
) -> ChunkData {
    let origin = Vec3::new(
        coord.x as f32 * CHUNK_SIZE,
        0.0,
        coord.y as f32 * CHUNK_SIZE,
    );

    let local_center = Vec3::new(
        origin.x + CHUNK_SIZE * 0.5,
        0.0,
        origin.z + CHUNK_SIZE * 0.5,
    );

    let center_s = map.sample(local_center.x, local_center.z);
    let frozen = center_s.temperature < -6.0;

    let far = is_far_ring(coord, pc);

    let center_grove = grove_value(forest, local_center.x, local_center.z, cfg.grove_freq);
    let profile = pick_profile(
        center_s.temperature,
        center_s.moisture,
        center_s.biome,
        center_grove,
    );

    let mut roots: Vec<Entity> = Vec::new();

    if far {
        generate_far_forest(
            commands, presets, forest, cfg, map, coord, origin, &mut roots,
        );
        return ChunkData {
            moss_mesh: None,
            roots,
            is_far: true,
        };
    }

    let mut canopy = CanopyField::new(Vec2::new(origin.x, origin.z));

    generate_canopy(
        commands,
        meshes,
        mesh_cache,
        presets,
        forest,
        cfg,
        map,
        coord,
        origin,
        &profile,
        &mut canopy,
        &mut roots,
    );
    canopy.finish();

    generate_understory(
        commands, meshes, mesh_cache, presets, forest, cfg, map, coord, origin, &profile, &canopy,
        &mut roots,
    );

    generate_shrubs(
        commands, presets, forest, cfg, map, coord, origin, &profile, &canopy, &mut roots,
    );

    let moss_mesh = generate_ground(
        commands, meshes, presets, map, coord, origin, frozen, &canopy, &mut roots,
    );

    generate_fungi(
        commands, meshes, presets, map, coord, origin, &profile, &canopy, &mut roots,
    );

    generate_debris(
        commands, presets, map, coord, origin, &profile, &canopy, &mut roots,
    );

    generate_rocks(commands, meshes, presets, map, coord, origin, &mut roots);
    generate_pads(commands, presets, map, coord, origin, &mut roots);

    ChunkData {
        moss_mesh,
        roots,
        is_far: false,
    }
}

// ==================== CANOPY ====================

#[allow(clippy::too_many_arguments)]
fn generate_canopy(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut TreeMeshCache,
    presets: &VegPresets,
    forest: &ForestNoise,
    cfg: &VegConfig,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    profile: &ForestProfile,
    canopy: &mut CanopyField,
    roots: &mut Vec<Entity>,
) {
    let cell = profile.canopy_spacing;

    for (i, j) in world_cells(origin, cell) {
        let r0 = hash2(i, j, 0x7EE0);
        let r1 = hash2(i, j, 0x7EE1);
        let r2 = hash2(i, j, 0x7EE2);
        let r3 = hash2(i, j, 0x7EE3);
        let r4 = hash2(i, j, 0x7EE4);
        let r5 = hash2(i, j, 0x7EE5);
        let r6 = hash2(i, j, 0x7EE6);

        let x = (i as f32 + r1) * cell;
        let z = (j as f32 + r2) * cell;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        if s.has_water()
            || s.flow > 0.10
            || s.lake > 0.10
            || s.river_channel > 0.05
            || s.river_bank > 0.50
            || s.elevation <= SEA_LEVEL + 0.5
            || s.elevation > cfg.tree_max_elevation
            || s.temperature < -6.0
        {
            continue;
        }

        let slope = slope_at(map, x, z);
        if slope > cfg.tree_max_slope {
            continue;
        }
        if !dry_land_clearance(map, x, z, 2.5) {
            continue;
        }

        let grove = grove_value(forest, x, z, cfg.grove_freq);
        let grove_gate = crate::util::smoothstep(cfg.grove_min, cfg.grove_max, grove);

        let climate = if s.biome == Biome::Savanna {
            savanna_tree_factor(s.moisture, s.temperature)
        } else {
            moisture_forest(s.moisture, s.temperature)
        };

        let altitude_gate = 1.0
            - crate::util::smoothstep(
                cfg.tree_max_elevation * 0.6,
                cfg.tree_max_elevation,
                s.elevation,
            );

        let slope_gate =
            1.0 - crate::util::smoothstep(cfg.tree_max_slope * 0.5, cfg.tree_max_slope, slope);

        let clearing = clearing_factor(forest, x, z);
        let clearing_gate = 1.0 - clearing * profile.clearing_strength;

        // В саванне оставляем отдельные деревья и за пределами рощ.
        let grove_density = if s.biome == Biome::Savanna {
            0.35 + grove_gate * 0.65
        } else {
            grove_gate
        };

        let density = (profile.canopy_density
            * grove_density
            * climate
            * altitude_gate
            * slope_gate
            * biome_factor(s.biome)
            * clearing_gate)
            .clamp(0.0, cfg.max_density);

        if r0 >= density {
            continue;
        }

        let species = pick_species_weighted(
            s.temperature,
            s.moisture,
            s.elevation,
            slope,
            s.flow,
            cfg.species_blend,
            r6,
        );
        let species = match s.biome {
            Biome::Savanna => {
                if r6 < 0.88 {
                    TreeSpecies::Quercus
                } else {
                    TreeSpecies::Lithodendron
                }
            }
            Biome::Canyon => {
                if r6 < 0.6 {
                    TreeSpecies::Crystallophytum
                } else {
                    species
                }
            }
            Biome::Swamp => {
                if r6 < 0.5 {
                    TreeSpecies::Quercus
                } else {
                    species
                }
            }
            _ => species,
        };

        let (age_scale, _is_sapling) = cfg.age_scale(r5);

        let tree_tuning = species.tuning(&presets.tuning);
        let branch_radius = tree_tuning
            .branches
            .as_ref()
            .map(|branches| {
                branches
                    .first_tier_length
                    .max(branches.last_tier_length)
                    + branches.sub_length
            })
            .unwrap_or(0.0);

        let tree_radius_approx = (branch_radius + tree_tuning.foliage_radius)
            * age_scale
            * super::tree::TREE_VISUAL_SCALE
            * tree_tuning.species_scale
            * presets.tuning.global_scale
            * tree_tuning.width_squeeze;

        let e = spawn_tree(
            commands,
            meshes,
            mesh_cache,
            presets,
            &presets.tuning,
            species,
            Vec3::new(x, s.elevation, z),
            r4 * std::f32::consts::TAU,
            age_scale,
            r1 * std::f32::consts::TAU,
            r3 * 1000.0,
            coord,
        );
        roots.push(e);

        let shadow_strength = if age_scale > 1.0 {
            0.9
        } else if age_scale > 0.7 {
            0.6
        } else {
            0.3
        };
        canopy.deposit(Vec2::new(x, z), tree_radius_approx, shadow_strength);

        if species == TreeSpecies::Betula {
            for g in 0..2u32 {
                if hash2(i, j, 0xBE71 + g) > 0.4 {
                    continue;
                }
                let gx = x + (hash2(i, j, 0xBE81 + g) - 0.5) * 6.0;
                let gz = z + (hash2(i, j, 0xBE91 + g) - 0.5) * 6.0;
                if owner_chunk_of(gx, gz) != coord {
                    continue;
                }
                let gs = map.sample(gx, gz);
                if gs.has_water() || gs.flow > 0.10 || gs.lake > 0.10 {
                    continue;
                }
                if gs.river_channel > 0.05 || gs.river_bank > 0.50 {
                    continue;
                }
                if gs.elevation <= SEA_LEVEL + 0.5 || gs.temperature < -5.0 || gs.temperature > 22.0
                {
                    continue;
                }
                if !dry_land_clearance(map, gx, gz, 1.5) {
                    continue;
                }

                let (age2, _) = cfg.age_scale(hash2(i, j, 0xBEB1 + g));
                let e = spawn_tree(
                    commands,
                    meshes,
                    mesh_cache,
                    presets,
                    &presets.tuning,
                    TreeSpecies::Betula,
                    Vec3::new(gx, gs.elevation, gz),
                    hash2(i, j, 0xBEA1 + g) * std::f32::consts::TAU,
                    age2,
                    hash2(i, j, 0xBEC1 + g) * std::f32::consts::TAU,
                    hash2(i, j, 0xBEE1 + g) * 1000.0,
                    coord,
                );
                roots.push(e);
                canopy.deposit(
                    Vec2::new(gx, gz),
                    tree_radius_approx * 1.0,
                    shadow_strength * 0.7,
                );
            }
        }

        if r6 < cfg.fallen_trunk_chance && age_scale > 0.9 {
            let fx = x + (hash2(i, j, 0xF00D) - 0.5) * 6.0;
            let fz = z + (hash2(i, j, 0xBEEF) - 0.5) * 6.0;
            if owner_chunk_of(fx, fz) != coord {
                continue;
            }
            let fs = map.sample(fx, fz);
            if fs.has_water() || fs.elevation <= SEA_LEVEL + 0.3 {
                continue;
            }
            let e = spawn_fallen_trunk(
                commands,
                presets,
                Vec3::new(fx, fs.elevation, fz),
                hash2(i, j, 0xABCD) * std::f32::consts::TAU,
                (hash2(i, j, 0xBCDE) * 100.0) as u8,
                0.9 + hash2(i, j, 0xCDEF) * 0.4,
            );
            roots.push(e);
        }
    }
}

fn clearing_factor(forest: &ForestNoise, x: f32, z: f32) -> f32 {
    let v = forest.perlin.get([x as f64 * 0.0005, z as f64 * 0.0005]) as f32;
    (v * 0.5 + 0.5).clamp(0.0, 1.0)
}

// ==================== UNDERSTORY ====================

#[allow(clippy::too_many_arguments)]
fn generate_understory(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mesh_cache: &mut TreeMeshCache,
    presets: &VegPresets,
    forest: &ForestNoise,
    cfg: &VegConfig,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    profile: &ForestProfile,
    canopy: &CanopyField,
    roots: &mut Vec<Entity>,
) {
    let cell = 3.0;

    for (i, j) in world_cells(origin, cell) {
        let r0 = hash2(i, j, 0x8A11);
        let r1 = hash2(i, j, 0x8A12);
        let r2 = hash2(i, j, 0x8A13);
        let r3 = hash2(i, j, 0x8A14);
        let r4 = hash2(i, j, 0x8A15);
        let r6 = hash2(i, j, 0x8A16);

        let x = (i as f32 + r1) * cell;
        let z = (j as f32 + r2) * cell;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let (shadow, edge) = canopy.sample(x, z);

        let density = profile.understory_density * (0.15 + edge * 0.85) * (1.0 - shadow * 0.5);

        if r0 >= density {
            continue;
        }

        let s = map.sample(x, z);
        if s.has_water()
            || s.flow > 0.10
            || s.lake > 0.10
            || s.river_channel > 0.05
            || s.river_bank > 0.50
            || s.elevation <= SEA_LEVEL + 0.5
            || s.temperature < -6.0
        {
            continue;
        }

        let _grove = grove_value(forest, x, z, cfg.grove_freq);

        let slope = slope_at(map, x, z);
        if slope > cfg.tree_max_slope {
            continue;
        }
        if !dry_land_clearance(map, x, z, 1.0) {
            continue;
        }

        if r3 < profile.fern_ratio {
            let sc = 0.55 + r4 * 0.55;
            let e = spawn_fern(
                commands,
                presets,
                Vec3::new(x, s.elevation, z),
                r1 * std::f32::consts::TAU,
                sc,
                r2 * std::f32::consts::TAU,
            );
            roots.push(e);
        } else {
            let species = pick_species_weighted(
                s.temperature,
                s.moisture,
                s.elevation,
                slope,
                s.flow,
                cfg.species_blend,
                r6,
            );

            let scale = 0.25 + r3 * 0.30;

            let e = spawn_tree(
                commands,
                meshes,
                mesh_cache,
                presets,
                &presets.tuning,
                species,
                Vec3::new(x, s.elevation, z),
                r4 * std::f32::consts::TAU,
                scale,
                r1 * std::f32::consts::TAU,
                r3 * 1000.0,
                coord,
            );
            roots.push(e);
        }
    }
}

// ==================== SHRUBS ====================

#[allow(clippy::too_many_arguments)]
fn generate_shrubs(
    commands: &mut Commands,
    presets: &VegPresets,
    forest: &ForestNoise,
    cfg: &VegConfig,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    profile: &ForestProfile,
    canopy: &CanopyField,
    roots: &mut Vec<Entity>,
) {
    let cell = cfg.bush_cell;

    for (i, j) in world_cells(origin, cell) {
        let r0 = hash2(i, j, 0xB055);
        let r1 = hash2(i, j, 0xB056);
        let r2 = hash2(i, j, 0xB057);
        let r3 = hash2(i, j, 0xB058);

        let x = (i as f32 + r1) * cell;
        let z = (j as f32 + r2) * cell;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        if s.has_water() {
            continue;
        }
        if s.elevation <= SEA_LEVEL + 0.3 || s.temperature < -6.0 {
            continue;
        }

        let (shadow, edge) = canopy.sample(x, z);

        let grove = grove_value(forest, x, z, cfg.grove_freq);
        let grove_edge = crate::util::smoothstep(0.15, cfg.grove_min, grove)
            * (1.0 - crate::util::smoothstep(cfg.grove_max, cfg.grove_max + 0.2, grove));

        let flood_bush_boost = s.floodplain * 0.15;
        let bank_suppress = 1.0 - crate::util::smoothstep(0.30, 0.70, s.river_bank);

        let shade_mul = (0.35 + edge * 0.65) * (1.0 - shadow * 0.55);

        let density = (cfg.bush_density_base
            + grove_edge * cfg.bush_edge_boost
            + moisture_forest(s.moisture, s.temperature) * 0.15)
            * bank_suppress
            * profile.shrub_density
            * shade_mul
            + flood_bush_boost;

        if r0 >= density {
            continue;
        }

        let e = if s.temperature < 6.0 || matches!(s.biome, Biome::Taiga | Biome::Tundra) {
            spawn_glowbush(
                commands,
                presets,
                Vec3::new(x, s.elevation + 0.2, z),
                r2 * std::f32::consts::TAU,
                0.6 + r3 * 0.5,
                r1 * std::f32::consts::TAU,
            )
        } else if s.biome == Biome::Savanna || s.moisture < 0.32 {
            spawn_succulent(
                commands,
                presets,
                Vec3::new(x, s.elevation + 0.1, z),
                r2 * std::f32::consts::TAU,
                0.7 + r3 * 0.6,
            )
        } else {
            spawn_cushion(
                commands,
                presets,
                Vec3::new(x, s.elevation + 0.18, z),
                r2 * std::f32::consts::TAU,
                0.9 + r3 * 0.6,
                r1 * std::f32::consts::TAU,
            )
        };
        roots.push(e);
    }
}

// ==================== GROUND COVER ====================

#[allow(clippy::too_many_arguments)]
fn generate_ground(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    presets: &VegPresets,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    frozen: bool,
    canopy: &CanopyField,
    roots: &mut Vec<Entity>,
) -> Option<Handle<Mesh>> {
    let mut moss_mesh_handle = None;

    if !frozen {
        let local_center = Vec3::new(
            origin.x + CHUNK_SIZE * 0.5,
            0.0,
            origin.z + CHUNK_SIZE * 0.5,
        );

        let mut blades: Vec<MossBlade> = Vec::new();

        for (i, j) in world_cells(origin, MOSS_CELL) {
            let r1 = hash2(i, j, 0x3A11);
            let r2 = hash2(i, j, 0x3A12);
            let r3 = hash2(i, j, 0x3A13);
            let r4 = hash2(i, j, 0x3A14);
            let r5 = hash2(i, j, 0x3A15);
            let r6 = hash2(i, j, 0x3A16);

            let x = (i as f32 + r1) * MOSS_CELL;
            let z = (j as f32 + r2) * MOSS_CELL;
            if owner_chunk_of(x, z) != coord {
                continue;
            }

            let s = map.sample(x, z);
            if s.has_water() || s.elevation <= SEA_LEVEL + 0.15 {
                continue;
            }
            if s.temperature < -8.0 {
                continue;
            }

            let (shadow, edge) = canopy.sample(x, z);
            let density = (1.0 - shadow * 0.80) * (0.7 + edge * 0.5);

            if r6 >= density {
                continue;
            }

            let (ca, cb): ([f32; 4], [f32; 4]) = if s.biome == Biome::Savanna {
                ([0.36, 0.22, 0.05, 1.0], [0.68, 0.48, 0.13, 1.0])
            } else if s.field > 0.35 && s.temperature >= 4.0 {
                ([0.30, 0.24, 0.05, 1.0], [0.45, 0.36, 0.08, 1.0])
            } else if s.temperature < 6.0 {
                ([0.16, 0.10, 0.22, 1.0], [0.22, 0.14, 0.28, 1.0])
            } else if s.moisture > 0.65 {
                ([0.04, 0.10, 0.05, 1.0], [0.07, 0.15, 0.07, 1.0])
            } else if s.moisture < 0.3 {
                ([0.03, 0.02, 0.03, 1.0], [0.06, 0.03, 0.04, 1.0])
            } else {
                ([0.05, 0.03, 0.06, 1.0], [0.09, 0.04, 0.08, 1.0])
            };
            let t = r3;
            let mut color = [
                ca[0] + (cb[0] - ca[0]) * t,
                ca[1] + (cb[1] - ca[1]) * t,
                ca[2] + (cb[2] - ca[2]) * t,
                1.0,
            ];
            let bright = 0.85 + r4 * 0.3;
            for c in color.iter_mut().take(3) {
                *c *= bright;
            }

            let savanna = s.biome == Biome::Savanna;

            let height = if savanna {
                0.28 + r3 * 0.40
            } else {
                0.10 + r3 * 0.18 + s.field * 0.15
            };

            blades.push(MossBlade {
                pos: Vec3::new(x, s.elevation, z),
                yaw: r4 * std::f32::consts::TAU,
                tilt: (r5 - 0.5) * 0.2,
                height,
                color,
            });

            if savanna {
                // Две дополнительные травинки образуют небольшой пучок.
                // Высоту поверхности проверяем отдельно для каждой.
                for k in 0..1u32 {
                    let angle = hash2(i, j, 0x3B10 + k) * std::f32::consts::TAU;
                    let distance = 0.25 + hash2(i, j, 0x3B20 + k) * 0.45;
                    let bx = x + angle.cos() * distance;
                    let bz = z + angle.sin() * distance;

                    if owner_chunk_of(bx, bz) != coord {
                        continue;
                    }

                    let ground = map.sample(bx, bz);

                    if ground.has_water()
                        || ground.biome != Biome::Savanna
                        || ground.elevation <= SEA_LEVEL + 0.15
                    {
                        continue;
                    }

                    let variation = hash2(i, j, 0x3B30 + k);

                    blades.push(MossBlade {
                        pos: Vec3::new(bx, ground.elevation, bz),
                        yaw: angle + variation * std::f32::consts::TAU,
                        tilt: (variation - 0.5) * 0.3,
                        height: height * (0.65 + variation * 0.55),
                        color,
                    });
                }
            }
        }

        if !blades.is_empty() {
            if let Some(base) = meshes.get(&presets.moss_blade_mesh) {
                let merged = build_moss_mesh(base, &blades, local_center);
                let handle = meshes.add(merged);
                let e = commands
                    .spawn((
                        Mesh3d(handle.clone()),
                        MeshMaterial3d(presets.moss_mat.clone()),
                        Transform::from_translation(local_center),
                        LodCull {
                            radius: MOSS_LOD_DIST,
                        },
                        VegetationChunk { coord },
                        NotShadowCaster,
                        InChunk,
                    ))
                    .id();
                roots.push(e);
                moss_mesh_handle = Some(handle);
            }
        }
    }

    for (i, j) in world_cells(origin, ROSETTE_CELL) {
        let r0 = hash2(i, j, 0x5050);
        let r1 = hash2(i, j, 0x5051);
        let r2 = hash2(i, j, 0x5052);

        if r0 >= 0.05 {
            continue;
        }

        let x = (i as f32 + r1) * ROSETTE_CELL;
        let z = (j as f32 + r2) * ROSETTE_CELL;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        if s.has_water() {
            continue;
        }
        if s.elevation < 50.0 || s.elevation > 2500.0 {
            continue;
        }
        if s.temperature < -5.0 {
            continue;
        }

        let (shadow, _) = canopy.sample(x, z);
        if shadow > 0.6 {
            continue;
        }

        let e = spawn_rosette(
            commands,
            presets,
            Vec3::new(x, s.elevation + 0.04, z),
            r2 * std::f32::consts::TAU,
            0.7 + r1 * 0.7,
        );
        roots.push(e);
    }

    moss_mesh_handle
}

// ==================== FUNGI (MERGED) ====================

#[allow(clippy::too_many_arguments)]
fn generate_fungi(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    presets: &VegPresets,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    profile: &ForestProfile,
    canopy: &CanopyField,
    roots: &mut Vec<Entity>,
) {
    let mut mb_chem = crate::vegetation_shapes::MeshBuilder::new();
    let mut mb_lumi = crate::vegetation_shapes::MeshBuilder::new();

    let chem_stem = meshes.get(&presets.chem_stem_mesh).cloned();
    let chem_cap = meshes.get(&presets.chem_cap_mesh).cloned();
    let lumi_stem = meshes.get(&presets.lumi_stem_mesh).cloned();
    let lumi_cap = meshes.get(&presets.lumi_cap_mesh).cloned();
    let (Some(cs), Some(cc), Some(ls), Some(lc)) = (chem_stem, chem_cap, lumi_stem, lumi_cap)
    else {
        return;
    };

    for (i, j) in world_cells(origin, FUNGUS_CELL) {
        let r0 = hash2(i, j, 0x0605);
        let r1 = hash2(i, j, 0x0606);
        let r2 = hash2(i, j, 0x0607);

        let x = (i as f32 + r1) * FUNGUS_CELL;
        let z = (j as f32 + r2) * FUNGUS_CELL;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        if s.has_water() || s.elevation <= SEA_LEVEL + 0.3 || s.moisture < 0.5 {
            continue;
        }

        let (shadow, _) = canopy.sample(x, z);
        let shade_boost = 0.30 + shadow * 0.90;
        let base_density = moisture_forest(s.moisture, s.temperature);
        let density = base_density * shade_boost * profile.glow_density.max(0.5);

        let pos = Vec3::new(x, s.elevation, z);

        if s.temperature < 6.0 {
            if r0 >= density * 0.25 {
                continue;
            }
            let scale = 0.6 + r1 * 0.7;
            append_mesh_to_mb(
                &mut mb_lumi,
                &ls,
                pos + Vec3::Y * (0.12 * scale),
                Quat::IDENTITY,
                Vec3::splat(scale),
            );
            append_mesh_to_mb(
                &mut mb_lumi,
                &lc,
                pos + Vec3::Y * (0.27 * scale),
                Quat::IDENTITY,
                Vec3::new(scale, scale * 0.65, scale),
            );
        } else {
            if r0 >= density * 0.20 {
                continue;
            }
            let scale = 0.7 + r1 * 0.6;
            append_mesh_to_mb(
                &mut mb_chem,
                &cs,
                pos + Vec3::Y * (0.25 * scale),
                Quat::IDENTITY,
                Vec3::splat(scale),
            );
            append_mesh_to_mb(
                &mut mb_chem,
                &cc,
                pos + Vec3::Y * (0.52 * scale),
                Quat::IDENTITY,
                Vec3::new(scale, scale * 0.6, scale),
            );
        }
    }

    if !mb_chem.is_empty() {
        let h = meshes.add(mb_chem.build());
        let e = commands
            .spawn((
                Mesh3d(h),
                MeshMaterial3d(presets.chem_cap_mat.clone()),
                Transform::from_translation(Vec3::ZERO),
                NotShadowCaster,
                InChunk,
            ))
            .id();
        roots.push(e);
    }
    if !mb_lumi.is_empty() {
        let h = meshes.add(mb_lumi.build());
        let e = commands
            .spawn((
                Mesh3d(h),
                MeshMaterial3d(presets.lumi_cap_mat.clone()),
                Transform::from_translation(Vec3::ZERO),
                NotShadowCaster,
                InChunk,
            ))
            .id();
        roots.push(e);
    }
}

// ==================== DEBRIS ====================

#[allow(clippy::too_many_arguments)]
fn generate_debris(
    commands: &mut Commands,
    presets: &VegPresets,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    profile: &ForestProfile,
    canopy: &CanopyField,
    roots: &mut Vec<Entity>,
) {
    let cell = 8.0;

    for (i, j) in world_cells(origin, cell) {
        let r0 = hash2(i, j, 0xD3B1);
        let r1 = hash2(i, j, 0xD3B2);
        let r2 = hash2(i, j, 0xD3B3);
        let r3 = hash2(i, j, 0xD3B4);

        let x = (i as f32 + r1) * cell;
        let z = (j as f32 + r2) * cell;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        if s.has_water() || s.elevation <= SEA_LEVEL + 0.3 {
            continue;
        }
        if s.temperature < -6.0 {
            continue;
        }

        let (shadow, _) = canopy.sample(x, z);
        let density = profile.deadwood_density * (0.4 + shadow * 0.6);
        if r0 >= density {
            continue;
        }

        let e = if r3 < 0.40 {
            spawn_stump(
                commands,
                presets,
                Vec3::new(x, s.elevation, z),
                r1 * std::f32::consts::TAU,
                0.7 + r2 * 0.6,
            )
        } else if r3 < 0.65 {
            spawn_fallen_trunk(
                commands,
                presets,
                Vec3::new(x, s.elevation, z),
                r2 * std::f32::consts::TAU,
                (r1 * 100.0) as u8,
                0.7 + r2 * 0.5,
            )
        } else {
            spawn_root_arc(
                commands,
                presets,
                Vec3::new(x, s.elevation, z),
                r1 * std::f32::consts::TAU,
                0.8 + r2 * 0.5,
            )
        };
        roots.push(e);
    }
}

// ==================== ROCKS (MERGED) ====================

fn generate_rocks(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    presets: &VegPresets,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    roots: &mut Vec<Entity>,
) {
    let mut mb = crate::vegetation_shapes::MeshBuilder::new();

    let rock_a = meshes.get(&presets.rock_mesh_a).cloned();
    let rock_b = meshes.get(&presets.rock_mesh_b).cloned();
    let rock_c = meshes.get(&presets.rock_mesh_c).cloned();
    let (Some(ra), Some(rb), Some(rc)) = (rock_a, rock_b, rock_c) else {
        return;
    };

    for (i, j) in world_cells(origin, ROCK_CELL) {
        let r0 = hash2(i, j, 0x0CC5);
        let r1 = hash2(i, j, 0x0CC6);
        let r2 = hash2(i, j, 0x0CC7);

        let x = (i as f32 + r1) * ROCK_CELL;
        let z = (j as f32 + r2) * ROCK_CELL;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        let alpine = s.elevation > 450.0;
        let rock_chance = if alpine { 0.18 } else { 0.06 };
        if r0 >= rock_chance {
            continue;
        }

        if s.water_depth > 0.4 || s.lake > 0.10 {
            continue;
        }
        if !s.has_water() && (s.flow > 0.12 || !dry_land_clearance(map, x, z, 1.0)) {
            continue;
        }

        let size_roll = hash2(i, j, 0x0CCA);
        let size_factor = hash2(i, j, 0x0CC9);
        let base = if size_roll < 0.60 {
            0.18 + size_factor * 0.30
        } else if size_roll < 0.90 {
            0.48 + size_factor * 0.45
        } else {
            0.93 + size_factor * 0.85
        };
        let base = if alpine { base * 1.25 } else { base };

        let sx = base * (0.75 + hash2(i, j, 0x0CCB) * 0.55);
        let sy = base * (0.55 + hash2(i, j, 0x0CCC) * 0.45);
        let sz = base * (0.75 + hash2(i, j, 0x0CCD) * 0.55);

        let yaw = hash2(i, j, 0x0CC6) * std::f32::consts::TAU;
        let tilt_x = (hash2(i, j, 0x0CCE) - 0.5) * 0.7;
        let tilt_z = (hash2(i, j, 0x0CCF) - 0.5) * 0.7;
        let rot = Quat::from_euler(EulerRot::YXZ, yaw, tilt_x, tilt_z);

        let variant = (hash2(i, j, 0x0CC8) * 3.0) as u8;
        let src = match variant % 3 {
            0 => &ra,
            1 => &rb,
            _ => &rc,
        };

        let y = if s.has_water() {
            s.elevation
        } else {
            s.elevation.max(SEA_LEVEL)
        };
        let sink = sy * 0.15;
        let pos = Vec3::new(x, y - sink, z);
        let scale = Vec3::new(sx, sy, sz);

        append_mesh_to_mb(&mut mb, src, pos, rot, scale);

        // Крупные камни — отдельная entity с коллизией.
        if base > 0.55 {
            let r = sx.max(sz) * 0.55;
            let e = commands
                .spawn((
                    Transform::from_translation(Vec3::new(x, y, z)),
                    SolidCollider { radius: r },
                    InChunk,
                ))
                .id();
            roots.push(e);
        }
    }

    if !mb.is_empty() {
        let mesh = mb.build();
        let h = meshes.add(mesh);
        let e = commands
            .spawn((
                Mesh3d(h),
                MeshMaterial3d(presets.rock_mat.clone()),
                Transform::from_translation(Vec3::ZERO),
                NotShadowCaster,
                InChunk,
            ))
            .id();
        roots.push(e);
    }
}

// ==================== PADS ====================

fn generate_pads(
    commands: &mut Commands,
    presets: &VegPresets,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    roots: &mut Vec<Entity>,
) {
    for (i, j) in world_cells(origin, PAD_CELL) {
        let r0 = hash2(i, j, 0x4E4E);
        let r1 = hash2(i, j, 0x4E4F);
        let r2 = hash2(i, j, 0x4E50);

        if r0 >= 0.45 {
            continue;
        }

        let x = (i as f32 + r1) * PAD_CELL;
        let z = (j as f32 + r2) * PAD_CELL;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        if !s.has_water() || s.water_depth > 2.0 {
            continue;
        }
        if s.lake < 0.30 && s.flow < 0.35 && s.elevation >= SEA_LEVEL {
            continue;
        }

        let e = spawn_pad(
            commands,
            presets,
            Vec3::new(x, s.water_level + 0.04, z),
            0.6 + r1 * 0.7,
            r2 * std::f32::consts::TAU,
            r1 * std::f32::consts::TAU,
        );
        roots.push(e);
    }
}

// ==================== FAR FOREST ====================

#[allow(clippy::too_many_arguments)]
fn generate_far_forest(
    commands: &mut Commands,
    presets: &VegPresets,
    forest: &ForestNoise,
    cfg: &VegConfig,
    map: &WorldMap,
    coord: IVec2,
    origin: Vec3,
    roots: &mut Vec<Entity>,
) {
    for (i, j) in world_cells(origin, FAR_TREE_CELL) {
        let r0 = hash2(i, j, 0xFA10);
        let r1 = hash2(i, j, 0xFA11);
        let r2 = hash2(i, j, 0xFA12);
        let r3 = hash2(i, j, 0xFA13);

        let x = (i as f32 + r1) * FAR_TREE_CELL;
        let z = (j as f32 + r2) * FAR_TREE_CELL;
        if owner_chunk_of(x, z) != coord {
            continue;
        }

        let s = map.sample(x, z);
        if s.has_water()
            || s.flow > 0.10
            || s.river_channel > 0.05
            || s.elevation <= SEA_LEVEL + 0.5
            || s.elevation > cfg.tree_max_elevation
            || s.temperature < -6.0
        {
            continue;
        }

        let grove = grove_value(forest, x, z, cfg.grove_freq);
        let grove_gate =
            crate::util::smoothstep(cfg.grove_min - 0.05, cfg.grove_max, grove);

        let eco = if s.biome == Biome::Savanna {
            savanna_tree_factor(s.moisture, s.temperature)
        } else {
            moisture_forest(s.moisture, s.temperature)
        };

        let grove_density = if s.biome == Biome::Savanna {
            0.35 + grove_gate * 0.65
        } else {
            grove_gate
        };

        let density = (0.55 * eco * grove_density * biome_factor(s.biome)).min(0.8);
        if r0 >= density {
            continue;
        }

        let yaw = r3 * std::f32::consts::TAU;
        let scl = 0.9 + r2 * 0.4;
        let cold = s.temperature < 10.0;
        let (crown_mesh, crown_mat, crown_y) = if cold {
            (
                presets.far_crown_cold_mesh.clone(),
                presets.far_foliage_mat_cold.clone(),
                8.5,
            )
        } else {
            (
                presets.far_crown_mesh.clone(),
                presets.far_foliage_mat.clone(),
                11.0,
            )
        };
        let root = commands
            .spawn((
                Transform::from_translation(Vec3::new(x, s.elevation, z))
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(scl, scl * (0.9 + r2 * 0.3), scl)),
                NotShadowCaster,
                InChunk,
            ))
            .id();
        commands.entity(root).with_children(|c| {
            c.spawn((
                Mesh3d(presets.far_trunk_mesh.clone()),
                MeshMaterial3d(presets.far_bark_mat.clone()),
                Transform::default(),
            ));
            c.spawn((
                Mesh3d(crown_mesh),
                MeshMaterial3d(crown_mat),
                Transform::from_xyz(0.0, crown_y, 0.0),
            ));
        });
        roots.push(root);
    }
}

// ==================== МЕНЕДЖЕР ====================

pub(super) fn chunk_manager(
    mut commands: Commands,
    player_q: Query<&Transform, (With<Player>, Without<VegetationChunk>)>,
    mut loaded: ResMut<LoadedChunks>,
    presets: Res<VegPresets>,
    forest: Res<ForestNoise>,
    cfg: Res<VegConfig>,
    map: Res<WorldMap>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mesh_cache: ResMut<TreeMeshCache>,
) {
    let Ok(pt) = player_q.single() else { return };
    let pc = world_to_chunk(pt.translation.x, pt.translation.z);

    let to_unload: Vec<IVec2> = loaded
        .chunks
        .iter()
        .filter(|(c, data)| {
            let d = (c.x - pc.x).abs().max((c.y - pc.y).abs());
            let now_far = is_far_ring(**c, pc);
            d > UNLOAD_DISTANCE || (d <= VIEW_DISTANCE && data.is_far != now_far)
        })
        .map(|(c, _)| *c)
        .collect();

    for coord in to_unload {
        if let Some(data) = loaded.chunks.remove(&coord) {
            for &e in &data.roots {
                let _ = commands.entity(e).try_despawn();
            }
            if let Some(h) = data.moss_mesh {
                meshes.remove(&h);
            }
        }
    }

    let mut wanted: Vec<IVec2> = Vec::new();
    for dz in -VIEW_DISTANCE..=VIEW_DISTANCE {
        for dx in -VIEW_DISTANCE..=VIEW_DISTANCE {
            let c = IVec2::new(pc.x + dx, pc.y + dz);
            if !loaded.chunks.contains_key(&c) {
                wanted.push(c);
            }
        }
    }
    wanted.sort_by_key(|c| (c.x - pc.x).pow(2) + (c.y - pc.y).pow(2));
    wanted.truncate(MAX_CHUNKS_PER_FRAME);

    for coord in wanted {
        let data = generate_chunk(
            &mut commands,
            &mut meshes,
            &mut mesh_cache,
            &presets,
            &forest,
            &cfg,
            &map,
            coord,
            pc,
        );
        loaded.chunks.insert(coord, data);
    }
}
