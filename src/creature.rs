//! Фауна Kepler-442b — ТРИ вида.
//!
//! Палитра — `graphics::palette::creature`. Все три вида имеют
//! тёплый оттенок альбедо, чтобы читаться под K-звездой.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::day_night::SunDirection;
use crate::graphics::palette::creature as cpal;
use crate::player::{Player, SolidCollider};
use crate::state::GameState;
use crate::util::smoothstep;
use crate::vegetation_shapes::hash2;
use crate::world::{Biome, WaterKind, WorldMap};

// ==================== КОНСТАНТЫ ====================

const TURN_RATE: f32 = 0.8;

const WILDLIFE_CELL: f32 = 400.0;
const SPAWN_DIST: f32 = 320.0;
const DESPAWN_DIST: f32 = 600.0;
const HERD_CHECK_INTERVAL: f32 = 1.0;
const MAX_PER_SPECIES: usize = 10;

const NEAR_AI_DIST: f32 = 200.0;
const LEG_CONFORM_DIST: f32 = 150.0;

const PLAYER_AVOID_DIST: f32 = 20.0;
const OBSTACLE_LOOKAHEAD: f32 = 2.5;

const STUCK_ESCAPE: f32 = 3.0;

const OBSTACLE_CELL: f32 = 8.0;

// Armatotherium
const ARMA_WALK: f32 = 0.9;
const ARMA_RADIUS: f32 = 1.6;
const ARMA_LEG_H: f32 = 0.95;
const ARMA_STRIDE: f32 = 1.4;

// Sablewing
const SABLE_SPEED: f32 = 4.5;
const SABLE_RADIUS: f32 = 0.7;
const SABLE_LEG_H: f32 = 0.45;
const SABLE_AVOID: f32 = 30.0;

// Thalassopod
const THAL_SPEED: f32 = 0.7;
const THAL_RADIUS: f32 = 1.1;
const THAL_LEG_H: f32 = 0.6;
const THAL_WADE_DEPTH: f32 = 1.2;

// ==================== КОМПОНЕНТЫ ====================

#[derive(Component)]
pub struct Fauna {
    pub species: FaunaSpecies,
    heading: f32,
    wander_timer: f32,
    anim_phase: f32,
    speed: f32,
    stuck_time: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaunaSpecies {
    Armatotherium,
    Sablewing,
    Thalassopod,
}

#[derive(Component)]
struct HerdCenter(Vec3);

#[derive(Component)]
struct FaunaLeg {
    front: bool,
    left: bool,
}

#[derive(Component)]
struct FaunaBody;

// ==================== РЕСУРСЫ ====================

#[derive(Resource)]
struct FaunaAssets {
    sphere: Handle<Mesh>,
    cuboid: Handle<Mesh>,
    arma_armor: Handle<Mesh>,
    arma_skin_mat: Handle<StandardMaterial>,
    arma_armor_mat: Handle<StandardMaterial>,
    arma_eye_mat: Handle<StandardMaterial>,
    sable_body_mat: Handle<StandardMaterial>,
    sable_crest_mat: Handle<StandardMaterial>,
    sable_eye_mat: Handle<StandardMaterial>,
    thal_skin_mat: Handle<StandardMaterial>,
    thal_fin_mat: Handle<StandardMaterial>,
    thal_eye_mat: Handle<StandardMaterial>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct HerdKey {
    cell: IVec2,
    species: u8,
}

#[derive(Resource, Default)]
struct ActiveHerds {
    herds: HashMap<HerdKey, HerdInfo>,
}

#[derive(Default)]
struct HerdInfo {
    entities: Vec<Entity>,
    center: Vec3,
}

#[derive(Resource, Default)]
struct ObstacleGrid {
    cells: HashMap<IVec2, Vec<(Vec3, f32)>>,
}

// ==================== ХЕЛПЕР ====================

fn srgb(c: Vec3) -> Color {
    Color::srgb(c.x, c.y, c.z)
}

fn srgb_a(c: Vec3, a: f32) -> Color {
    Color::srgba(c.x, c.y, c.z, a)
}

// ==================== SETUP ====================

fn setup_fauna_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let sphere = meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap());
    let cuboid = meshes.add(Cuboid::new(0.5, 0.4, 0.7));

    // ---------- ARMATOTHERIUM ----------
    let arma_armor = meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap());
    let arma_skin_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::ARMA_SKIN),
        perceptual_roughness: 0.88,
        ..default()
    });
    let arma_armor_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::ARMA_ARMOR),
        perceptual_roughness: 0.45,
        metallic: 0.18,
        ..default()
    });
    let arma_eye_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::ARMA_EYE),
        emissive: LinearRgba::new(
            cpal::ARMA_EYE_EMISSIVE.0,
            cpal::ARMA_EYE_EMISSIVE.1,
            cpal::ARMA_EYE_EMISSIVE.2,
            cpal::ARMA_EYE_EMISSIVE.3,
        ),
        ..default()
    });

    // ---------- SABLEWING ----------
    let sable_body_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::SABLE_BODY),
        perceptual_roughness: 0.62,
        ..default()
    });
    let sable_crest_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::SABLE_CREST),
        emissive: LinearRgba::new(
            cpal::SABLE_CREST_EMISSIVE.0,
            cpal::SABLE_CREST_EMISSIVE.1,
            cpal::SABLE_CREST_EMISSIVE.2,
            cpal::SABLE_CREST_EMISSIVE.3,
        ),
        ..default()
    });
    let sable_eye_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::SABLE_EYE),
        emissive: LinearRgba::new(
            cpal::SABLE_EYE_EMISSIVE.0,
            cpal::SABLE_EYE_EMISSIVE.1,
            cpal::SABLE_EYE_EMISSIVE.2,
            cpal::SABLE_EYE_EMISSIVE.3,
        ),
        ..default()
    });

    // ---------- THALASSOPOD ----------
    let thal_skin_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::THAL_SKIN),
        perceptual_roughness: 0.70,
        ..default()
    });
    let thal_fin_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::THAL_FIN),
        perceptual_roughness: 0.55,
        ..default()
    });
    let thal_eye_mat = materials.add(StandardMaterial {
        base_color: srgb(cpal::THAL_EYE),
        emissive: LinearRgba::new(
            cpal::THAL_EYE_EMISSIVE.0,
            cpal::THAL_EYE_EMISSIVE.1,
            cpal::THAL_EYE_EMISSIVE.2,
            cpal::THAL_EYE_EMISSIVE.3,
        ),
        ..default()
    });

    commands.insert_resource(FaunaAssets {
        sphere,
        cuboid,
        arma_armor,
        arma_skin_mat,
        arma_armor_mat,
        arma_eye_mat,
        sable_body_mat,
        sable_crest_mat,
        sable_eye_mat,
        thal_skin_mat,
        thal_fin_mat,
        thal_eye_mat,
    });
}

// ==================== СРЕДА ОБИТАНИЯ ====================

fn arma_habitat(map: &WorldMap, p: Vec3) -> f32 {
    let s = map.sample(p.x, p.z);
    if s.has_water() || matches!(s.biome, Biome::SnowPeaks) {
        return 0.0;
    }
    if s.temperature < 6.0 || s.temperature > 28.0 {
        return 0.0;
    }
    if s.moisture < 0.30 {
        return 0.0;
    }
    let h = s.elevation;
    let hx = map.sample(p.x + 3.0, p.z).elevation;
    let hz = map.sample(p.x, p.z + 3.0).elevation;
    let slope = ((hx - h).powi(2) + (hz - h).powi(2)).sqrt() / 3.0;
    if slope > 0.35 {
        return 0.0;
    }
    0.2 + s.moisture * 0.5
}

fn sable_habitat(map: &WorldMap, p: Vec3) -> bool {
    let s = map.sample(p.x, p.z);
    if s.has_water() {
        return false;
    }
    matches!(s.biome, Biome::Forest | Biome::Rainforest | Biome::Taiga)
        && s.temperature > -4.0
        && s.elevation < 900.0
}

fn thal_habitat(map: &WorldMap, p: Vec3) -> bool {
    let s = map.sample(p.x, p.z);
    s.has_water()
        && s.water_depth < THAL_WADE_DEPTH
        && s.water_depth > 0.08
        && matches!(s.water_kind, WaterKind::River | WaterKind::Lake)
        && s.temperature > 0.0
}

fn terrain_gradient(map: &WorldMap, pos: Vec3, angle: f32) -> f32 {
    let dir = Vec3::new(angle.sin(), 0.0, -angle.cos());
    let h0 = map.sample(pos.x, pos.z).elevation;
    let h1 = map
        .sample(pos.x + dir.x * 2.0, pos.z + dir.z * 2.0)
        .elevation;
    let h2 = map
        .sample(pos.x + dir.x * 5.0, pos.z + dir.z * 5.0)
        .elevation;
    ((h1 - h0) / 2.0).abs() + ((h2 - h1) / 3.0).abs()
}

// ==================== СПАВН ОСОБИ ====================

fn spawn_fauna(
    commands: &mut Commands,
    a: &FaunaAssets,
    species: FaunaSpecies,
    pos: Vec3,
    heading: f32,
    herd_center: Vec3,
    index: usize,
) -> Entity {
    let idx = index as i32;
    let seed_h = hash2(idx, idx, 0x1A2B);

    let (speed, radius, leg_h) = match species {
        FaunaSpecies::Armatotherium => (ARMA_WALK * (0.85 + seed_h * 0.3), ARMA_RADIUS, ARMA_LEG_H),
        FaunaSpecies::Sablewing => (
            SABLE_SPEED * (0.9 + seed_h * 0.2),
            SABLE_RADIUS,
            SABLE_LEG_H,
        ),
        FaunaSpecies::Thalassopod => (THAL_SPEED * (0.85 + seed_h * 0.3), THAL_RADIUS, THAL_LEG_H),
    };

    let root = commands
        .spawn((
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(heading)),
            Fauna {
                species,
                heading,
                wander_timer: 2.0,
                anim_phase: seed_h * TAU,
                speed,
                stuck_time: 0.0,
            },
            HerdCenter(herd_center),
            SolidCollider { radius },
            Name::new(format!("{species:?}")),
        ))
        .id();

    let body_root = commands.spawn((Transform::default(), FaunaBody)).id();
    commands.entity(root).add_child(body_root);

    match species {
        FaunaSpecies::Armatotherium => {
            commands.entity(body_root).with_children(|c| {
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.arma_skin_mat.clone()),
                    Transform::from_xyz(0.0, 1.05, 0.0).with_scale(Vec3::new(0.85, 0.8, 1.75)),
                ));
                for i in 0..6u32 {
                    let z = -1.1 + i as f32 * 0.44;
                    let taper = 1.0 - (i as f32 - 2.5).abs() * 0.06;
                    c.spawn((
                        Mesh3d(a.arma_armor.clone()),
                        MeshMaterial3d(a.arma_armor_mat.clone()),
                        Transform::from_xyz(0.0, 1.38, z).with_scale(Vec3::new(
                            0.9 * taper,
                            0.32,
                            0.44,
                        )),
                    ));
                }
                c.spawn((
                    Mesh3d(a.cuboid.clone()),
                    MeshMaterial3d(a.arma_skin_mat.clone()),
                    Transform::from_xyz(0.0, 1.12, -1.85),
                ));
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.arma_eye_mat.clone()),
                    Transform::from_xyz(0.2, 1.16, -2.1).with_scale(Vec3::splat(0.07)),
                ));
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.arma_eye_mat.clone()),
                    Transform::from_xyz(-0.2, 1.16, -2.1).with_scale(Vec3::splat(0.07)),
                ));
            });
            for (front, left, x, z) in [
                (true, true, -0.55, -0.95),
                (true, false, 0.55, -0.95),
                (false, true, -0.55, 0.95),
                (false, false, 0.55, 0.95),
            ] {
                commands.entity(root).with_children(|c| {
                    c.spawn((Transform::from_xyz(x, leg_h, z), FaunaLeg { front, left }))
                        .with_children(|p| {
                            p.spawn((
                                Mesh3d(a.sphere.clone()),
                                MeshMaterial3d(a.arma_skin_mat.clone()),
                                Transform::from_xyz(0.0, -0.45, 0.0)
                                    .with_scale(Vec3::new(0.17, 0.55, 0.17)),
                            ));
                        });
                });
            }
        }
        FaunaSpecies::Sablewing => {
            commands.entity(body_root).with_children(|c| {
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.sable_body_mat.clone()),
                    Transform::from_xyz(0.0, 0.55, 0.0).with_scale(Vec3::new(0.32, 0.30, 0.65)),
                ));
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.sable_body_mat.clone()),
                    Transform::from_xyz(0.0, 0.72, -0.62).with_scale(Vec3::splat(0.22)),
                ));
                c.spawn((
                    Mesh3d(a.cuboid.clone()),
                    MeshMaterial3d(a.sable_crest_mat.clone()),
                    Transform::from_xyz(0.0, 0.88, -0.15).with_scale(Vec3::new(0.05, 0.28, 0.45)),
                ));
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.sable_eye_mat.clone()),
                    Transform::from_xyz(0.09, 0.74, -0.75).with_scale(Vec3::splat(0.05)),
                ));
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.sable_eye_mat.clone()),
                    Transform::from_xyz(-0.09, 0.74, -0.75).with_scale(Vec3::splat(0.05)),
                ));
            });
            for (front, left, x, z) in [
                (true, true, -0.18, -0.3),
                (true, false, 0.18, -0.3),
                (false, true, -0.18, 0.3),
                (false, false, 0.18, 0.3),
            ] {
                commands.entity(root).with_children(|c| {
                    c.spawn((Transform::from_xyz(x, leg_h, z), FaunaLeg { front, left }))
                        .with_children(|p| {
                            p.spawn((
                                Mesh3d(a.sphere.clone()),
                                MeshMaterial3d(a.sable_body_mat.clone()),
                                Transform::from_xyz(0.0, -0.22, 0.0)
                                    .with_scale(Vec3::new(0.07, 0.45, 0.07)),
                            ));
                        });
                });
            }
        }
        FaunaSpecies::Thalassopod => {
            commands.entity(body_root).with_children(|c| {
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.thal_skin_mat.clone()),
                    Transform::from_xyz(0.0, 0.75, 0.0).with_scale(Vec3::new(0.55, 0.5, 1.25)),
                ));
                c.spawn((
                    Mesh3d(a.cuboid.clone()),
                    MeshMaterial3d(a.thal_fin_mat.clone()),
                    Transform::from_xyz(0.0, 1.15, 0.2).with_scale(Vec3::new(0.06, 0.35, 0.8)),
                ));
                c.spawn((
                    Mesh3d(a.cuboid.clone()),
                    MeshMaterial3d(a.thal_skin_mat.clone()),
                    Transform::from_xyz(0.0, 0.65, -1.15).with_scale(Vec3::new(0.4, 0.28, 0.8)),
                ));
                c.spawn((
                    Mesh3d(a.cuboid.clone()),
                    MeshMaterial3d(a.thal_fin_mat.clone()),
                    Transform::from_xyz(0.55, 0.5, -0.5)
                        .with_rotation(Quat::from_rotation_z(-0.5))
                        .with_scale(Vec3::new(0.45, 0.06, 0.3)),
                ));
                c.spawn((
                    Mesh3d(a.cuboid.clone()),
                    MeshMaterial3d(a.thal_fin_mat.clone()),
                    Transform::from_xyz(-0.55, 0.5, -0.5)
                        .with_rotation(Quat::from_rotation_z(0.5))
                        .with_scale(Vec3::new(0.45, 0.06, 0.3)),
                ));
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.thal_eye_mat.clone()),
                    Transform::from_xyz(0.16, 0.85, -1.25).with_scale(Vec3::splat(0.06)),
                ));
                c.spawn((
                    Mesh3d(a.sphere.clone()),
                    MeshMaterial3d(a.thal_eye_mat.clone()),
                    Transform::from_xyz(-0.16, 0.85, -1.25).with_scale(Vec3::splat(0.06)),
                ));
            });
            for (front, left, x, z) in [
                (true, true, -0.35, -0.55),
                (true, false, 0.35, -0.55),
                (false, true, -0.35, 0.55),
                (false, false, 0.35, 0.55),
            ] {
                commands.entity(root).with_children(|c| {
                    c.spawn((Transform::from_xyz(x, leg_h, z), FaunaLeg { front, left }))
                        .with_children(|p| {
                            p.spawn((
                                Mesh3d(a.sphere.clone()),
                                MeshMaterial3d(a.thal_skin_mat.clone()),
                                Transform::from_xyz(0.0, -0.3, 0.0)
                                    .with_scale(Vec3::new(0.12, 0.62, 0.12)),
                            ));
                        });
                });
            }
        }
    }

    let _ = srgb_a; // зарезервировано под будущее (полупрозрачные части)
    root
}

// ==================== SPATIAL HASH ====================

fn build_obstacle_grid(
    mut grid: ResMut<ObstacleGrid>,
    obstacles: Query<(&GlobalTransform, &SolidCollider)>,
) {
    grid.cells.clear();
    for (tf, col) in &obstacles {
        let p = tf.translation();
        let r = col.radius;
        let min_x = ((p.x - r) / OBSTACLE_CELL).floor() as i32;
        let max_x = ((p.x + r) / OBSTACLE_CELL).floor() as i32;
        let min_z = ((p.z - r) / OBSTACLE_CELL).floor() as i32;
        let max_z = ((p.z + r) / OBSTACLE_CELL).floor() as i32;
        for cz in min_z..=max_z {
            for cx in min_x..=max_x {
                grid.cells
                    .entry(IVec2::new(cx, cz))
                    .or_default()
                    .push((p, r));
            }
        }
    }
}

fn is_blocked(grid: &ObstacleGrid, lookahead: Vec3, origin: Vec3, species: FaunaSpecies) -> bool {
    let cx = (lookahead.x / OBSTACLE_CELL).floor() as i32;
    let cz = (lookahead.z / OBSTACLE_CELL).floor() as i32;

    for dz in -1..=1 {
        for dx in -1..=1 {
            let key = IVec2::new(cx + dx, cz + dz);
            let Some(list) = grid.cells.get(&key) else {
                continue;
            };
            for &(cp, col_radius) in list {
                let ddx = lookahead.x - cp.x;
                if ddx.abs() > 5.0 {
                    continue;
                }
                let ddz = lookahead.z - cp.z;
                if ddz.abs() > 5.0 {
                    continue;
                }
                let min_d = col_radius + 0.8;

                if species == FaunaSpecies::Sablewing && min_d > 1.3 {
                    let to_col = Vec2::new(cp.x - origin.x, cp.z - origin.z);
                    if to_col.length() > 2.2 {
                        continue;
                    }
                }
                if ddx * ddx + ddz * ddz < min_d * min_d {
                    return true;
                }
            }
        }
    }
    false
}

// ==================== МЕНЕДЖЕР ПОПУЛЯЦИЙ ====================

fn fauna_manager(
    mut commands: Commands,
    time: Res<Time>,
    player_q: Query<&Transform, (With<Player>, Without<Fauna>)>,
    fauna_q: Query<&Fauna>,
    assets: Res<FaunaAssets>,
    map: Res<WorldMap>,
    mut active: ResMut<ActiveHerds>,
    mut check_timer: Local<f32>,
) {
    let Ok(pt) = player_q.single() else { return };

    let mut to_remove: Vec<HerdKey> = Vec::new();
    for (key, info) in active.herds.iter() {
        if info.center.distance(pt.translation) > DESPAWN_DIST {
            for &e in &info.entities {
                let _ = commands.entity(e).try_despawn();
            }
            to_remove.push(*key);
        }
    }
    for key in to_remove {
        active.herds.remove(&key);
    }

    *check_timer -= time.delta_secs();
    if *check_timer > 0.0 {
        return;
    }
    *check_timer = HERD_CHECK_INTERVAL;

    let pcell = IVec2::new(
        (pt.translation.x / WILDLIFE_CELL).floor() as i32,
        (pt.translation.z / WILDLIFE_CELL).floor() as i32,
    );

    let mut arma_count = 0usize;
    let mut sable_count = 0usize;
    let mut thal_count = 0usize;
    for f in fauna_q.iter() {
        match f.species {
            FaunaSpecies::Armatotherium => arma_count += 1,
            FaunaSpecies::Sablewing => sable_count += 1,
            FaunaSpecies::Thalassopod => thal_count += 1,
        }
    }

    let species_list = [
        (FaunaSpecies::Armatotherium, 0u8, 0.20),
        (FaunaSpecies::Sablewing, 1, 0.30),
        (FaunaSpecies::Thalassopod, 2, 0.35),
    ];

    for dz in -1..=1 {
        for dx in -1..=1 {
            let cell = IVec2::new(pcell.x + dx, pcell.y + dz);
            let center = cell_center(cell);
            if center.distance(pt.translation) > SPAWN_DIST {
                continue;
            }

            for &(species, sid, chance) in &species_list {
                let key = HerdKey { cell, species: sid };
                if active.herds.contains_key(&key) {
                    continue;
                }

                let habitat_ok = match species {
                    FaunaSpecies::Armatotherium => arma_habitat(&map, center) > 0.0,
                    FaunaSpecies::Sablewing => sable_habitat(&map, center),
                    FaunaSpecies::Thalassopod => thal_habitat(&map, center),
                };
                if !habitat_ok {
                    continue;
                }

                let roll = hash2(cell.x ^ (sid as i32 * 7919), cell.y, 0xA24A + sid as u32);

                let cur_count = match species {
                    FaunaSpecies::Armatotherium => arma_count,
                    FaunaSpecies::Sablewing => sable_count,
                    FaunaSpecies::Thalassopod => thal_count,
                };
                if roll >= chance || cur_count >= MAX_PER_SPECIES {
                    continue;
                }

                let r2 = hash2(cell.x, cell.y, 0xA24B + sid as u32);
                let count = match species {
                    FaunaSpecies::Armatotherium => 2 + (r2 * 5.0) as usize,
                    FaunaSpecies::Sablewing => 2 + (r2 * 3.0) as usize,
                    FaunaSpecies::Thalassopod => 1 + (r2 * 1.6) as usize,
                };
                let count = count.min(MAX_PER_SPECIES - cur_count).max(1);

                let mut anchor: Option<Vec3> = None;
                for attempt in 0..8u32 {
                    let jx = (hash2(cell.x, cell.y, 0xA24D + attempt) - 0.5) * WILDLIFE_CELL * 0.6;
                    let jz = (hash2(cell.x, cell.y, 0xA25D + attempt) - 0.5) * WILDLIFE_CELL * 0.6;
                    let p = center + Vec3::new(jx, 0.0, jz);
                    let ps = map.sample(p.x, p.z);
                    let ok = match species {
                        FaunaSpecies::Armatotherium => arma_habitat(&map, p) > 0.0,
                        FaunaSpecies::Sablewing => sable_habitat(&map, p),
                        FaunaSpecies::Thalassopod => thal_habitat(&map, p),
                    };
                    if ok {
                        let y = if species == FaunaSpecies::Thalassopod {
                            ps.water_level - ps.water_depth * 0.5
                        } else {
                            ps.elevation
                        };
                        anchor = Some(Vec3::new(p.x, y, p.z));
                        break;
                    }
                }
                let Some(anchor) = anchor else { continue };

                let info = active.herds.entry(key).or_insert(HerdInfo {
                    entities: Vec::new(),
                    center: anchor,
                });

                for i in 0..count {
                    let ox = (hash2(cell.x, cell.y, 0xA27D + i as u32) - 0.5) * 9.0;
                    let oz = (hash2(cell.x, cell.y, 0xA28D + i as u32) - 0.5) * 9.0;
                    let mut p = anchor + Vec3::new(ox, 0.0, oz);
                    let ps = map.sample(p.x, p.z);
                    if species == FaunaSpecies::Thalassopod {
                        if !thal_habitat(&map, p) {
                            continue;
                        }
                        p.y = ps.water_level - ps.water_depth * 0.5;
                    } else {
                        if ps.has_water() || matches!(ps.biome, Biome::SnowPeaks) {
                            continue;
                        }
                        p.y = ps.elevation;
                    }
                    let h = hash2(cell.x, cell.y, 0xA29D + i as u32 + sid as u32) * TAU;
                    let e = spawn_fauna(&mut commands, &assets, species, p, h, anchor, i);
                    info.entities.push(e);
                    match species {
                        FaunaSpecies::Armatotherium => arma_count += 1,
                        FaunaSpecies::Sablewing => sable_count += 1,
                        FaunaSpecies::Thalassopod => thal_count += 1,
                    }
                }

                if info.entities.is_empty() {
                    active.herds.remove(&key);
                }
            }
        }
    }
}

fn cell_center(cell: IVec2) -> Vec3 {
    Vec3::new(
        (cell.x as f32 + 0.5) * WILDLIFE_CELL,
        0.0,
        (cell.y as f32 + 0.5) * WILDLIFE_CELL,
    )
}

// ==================== ИИ ====================

fn fauna_ai(
    time: Res<Time>,
    player_q: Query<&Transform, (With<Player>, Without<Fauna>)>,
    mut q: Query<(&mut Fauna, &mut Transform, &HerdCenter), Without<Player>>,
    map: Res<WorldMap>,
    grid: Res<ObstacleGrid>,
) {
    let Ok(pt) = player_q.single() else { return };
    let dt = time.delta_secs();
    let t = time.elapsed_secs();

    for (mut f, mut tr, herd) in q.iter_mut() {
        let dist_to_player = tr.translation.distance(pt.translation);
        let near = dist_to_player < NEAR_AI_DIST;

        f.wander_timer -= dt;
        if f.wander_timer <= 0.0 {
            let r1 = ((t * 12.9898 + f.heading * 78.233).fract() * 43758.5453).fract();
            let r2 = ((t * 39.3467 + f.heading * 11.135).fract() * 24634.6345).fract();
            f.heading += (r1 - 0.5) * 1.8;
            f.wander_timer = 3.0 + r2 * 6.0;
        }

        let mut desired_heading: Option<f32> = None;
        let mut urgency = 0.0;

        let avoid_dist = match f.species {
            FaunaSpecies::Sablewing => SABLE_AVOID,
            _ => PLAYER_AVOID_DIST,
        };
        if dist_to_player < avoid_dist {
            let to_player = tr.translation - pt.translation;
            desired_heading = Some(to_player.x.atan2(-to_player.z));
            urgency = 1.0 - dist_to_player / avoid_dist;
        } else {
            let to_center = herd.0 - tr.translation;
            let cd = to_center.length();
            let home_radius = match f.species {
                FaunaSpecies::Thalassopod => 25.0,
                _ => 14.0,
            };
            if cd > home_radius {
                desired_heading = Some(to_center.x.atan2(-to_center.z));
                urgency = 0.5;
            }
        }

        if let Some(target) = desired_heading {
            let mut diff = target - f.heading;
            while diff > PI {
                diff -= TAU;
            }
            while diff < -PI {
                diff += TAU;
            }
            let mult = match f.species {
                FaunaSpecies::Sablewing => 3.0,
                _ => 2.0,
            };
            let max_delta = TURN_RATE * dt * (1.0 + urgency * mult);
            f.heading += diff.clamp(-max_delta, max_delta);
        }

        let dir = Vec3::new(f.heading.sin(), 0.0, -f.heading.cos());

        if near {
            let lookahead = tr.translation + dir * OBSTACLE_LOOKAHEAD;
            if is_blocked(&grid, lookahead, tr.translation, f.species) {
                f.heading += TURN_RATE * dt * 4.0 + 0.15;
                f.anim_phase += dt * 0.5;
                continue;
            }

            if f.species != FaunaSpecies::Thalassopod {
                let g = terrain_gradient(&map, tr.translation, f.heading);
                if g > 0.55 {
                    f.heading += TURN_RATE * dt * 3.0 + 0.3;
                    f.anim_phase += dt * 0.5;
                    continue;
                }
            }
        }

        let new = tr.translation + dir * f.speed * dt;
        let next = map.sample(new.x, new.z);

        let rejected = match f.species {
            FaunaSpecies::Armatotherium => {
                (next.has_water() && next.water_depth > 0.4)
                    || matches!(next.biome, Biome::SnowPeaks)
                    || (next.elevation - tr.translation.y).abs() > 0.6
            }
            FaunaSpecies::Sablewing => {
                !sable_habitat(&map, new) || (next.elevation - tr.translation.y).abs() > 0.9
            }
            FaunaSpecies::Thalassopod => {
                !next.has_water()
                    || next.water_depth > THAL_WADE_DEPTH
                    || !matches!(next.water_kind, WaterKind::River | WaterKind::Lake)
            }
        };

        if rejected {
            f.stuck_time += dt;
            f.heading += (1.6 + 0.4) * dt;
            if f.stuck_time > STUCK_ESCAPE {
                f.stuck_time = 0.0;
                tr.translation = new;
                tr.translation.y = match f.species {
                    FaunaSpecies::Thalassopod => {
                        if next.has_water() {
                            next.water_level - next.water_depth * 0.5
                        } else {
                            next.elevation
                        }
                    }
                    _ => next.elevation,
                };
            }
            continue;
        }
        f.stuck_time = 0.0;

        tr.translation = new;
        tr.translation.y = match f.species {
            FaunaSpecies::Thalassopod => {
                if next.has_water() {
                    next.water_level - next.water_depth * 0.5
                } else {
                    next.elevation
                }
            }
            _ => next.elevation,
        };

        let stride = match f.species {
            FaunaSpecies::Armatotherium => ARMA_STRIDE,
            FaunaSpecies::Sablewing => 1.0,
            FaunaSpecies::Thalassopod => 1.1,
        };
        f.anim_phase += (f.speed * dt / stride) * TAU;
    }
}

// ==================== АНИМАЦИЯ ====================

fn fauna_anim(
    player_q: Query<
        &Transform,
        (
            With<Player>,
            Without<Fauna>,
            Without<FaunaLeg>,
            Without<FaunaBody>,
        ),
    >,
    mut q: Query<
        (&Fauna, &mut Transform, &Children),
        (Without<Player>, Without<FaunaLeg>, Without<FaunaBody>),
    >,
    mut legs: Query<
        (Entity, &FaunaLeg, &mut Transform),
        (Without<Player>, Without<Fauna>, Without<FaunaBody>),
    >,
    mut bodies: Query<
        &mut Transform,
        (
            With<FaunaBody>,
            Without<Player>,
            Without<Fauna>,
            Without<FaunaLeg>,
        ),
    >,
    map: Res<WorldMap>,
) {
    let Ok(pt) = player_q.single() else { return };

    for (f, mut tr, children) in q.iter_mut() {
        let dist = tr.translation.distance(pt.translation);

        if f.species != FaunaSpecies::Thalassopod {
            let d = 1.2;
            let p = tr.translation;
            let hl = map.sample(p.x - d, p.z).elevation;
            let hr = map.sample(p.x + d, p.z).elevation;
            let hb = map.sample(p.x, p.z - d).elevation;
            let hf = map.sample(p.x, p.z + d).elevation;
            let normal = Vec3::new(hl - hr, 2.0 * d, hb - hf).normalize();
            let up = Vec3::Y.lerp(normal, 0.6).normalize();
            tr.rotation = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(f.heading);
        } else {
            tr.rotation = Quat::from_rotation_y(f.heading);
        }

        if dist > LEG_CONFORM_DIST {
            continue;
        }

        let (bob, roll, pitch, leg_amp) = match f.species {
            FaunaSpecies::Armatotherium => (0.025, 0.012, 0.015, 0.18),
            FaunaSpecies::Sablewing => (0.06, 0.03, 0.05, 0.45),
            FaunaSpecies::Thalassopod => (0.02, 0.010, 0.012, 0.15),
        };

        let bob = (f.anim_phase * 2.0).sin() * bob;
        let roll = (f.anim_phase).sin() * roll;
        let pitch = (f.anim_phase * 2.0 + 0.7).sin() * pitch;

        for child in children.iter() {
            if let Ok(mut body_tr) = bodies.get_mut(child) {
                body_tr.translation.y = bob;
                body_tr.rotation = Quat::from_euler(EulerRot::XYZ, pitch, 0.0, roll);
            }
        }

        for child in children.iter() {
            let Ok((_, leg, mut pivot)) = legs.get_mut(child) else {
                continue;
            };
            let off_x = match f.species {
                FaunaSpecies::Armatotherium => 0.55,
                FaunaSpecies::Sablewing => 0.18,
                FaunaSpecies::Thalassopod => 0.35,
            };
            let off_z = match f.species {
                FaunaSpecies::Armatotherium => 0.95,
                FaunaSpecies::Sablewing => 0.30,
                FaunaSpecies::Thalassopod => 0.55,
            };
            let off_local = Vec3::new(
                if leg.left { -off_x } else { off_x },
                0.0,
                if leg.front { -off_z } else { off_z },
            );
            let root_q = tr.rotation;
            let foot_world = tr.translation + root_q * off_local;
            let foot_ground = if f.species == FaunaSpecies::Thalassopod {
                tr.translation.y
            } else {
                map.sample(foot_world.x, foot_world.z).elevation
            };
            let delta = (foot_ground - tr.translation.y).clamp(-0.3, 0.3);

            let offset = if leg.front == leg.left { 0.0 } else { PI };
            let phase = f.anim_phase + offset;
            pivot.translation.y = leg_h_for(f.species) + delta;
            pivot.rotation = Quat::from_rotation_x(phase.sin() * leg_amp);
        }
    }
}

fn leg_h_for(s: FaunaSpecies) -> f32 {
    match s {
        FaunaSpecies::Armatotherium => ARMA_LEG_H,
        FaunaSpecies::Sablewing => SABLE_LEG_H,
        FaunaSpecies::Thalassopod => THAL_LEG_H,
    }
}

// ==================== ГЛАЗА ====================

fn update_eyeshine(
    sun_dir: Res<SunDirection>,
    assets: Res<FaunaAssets>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut last_glow: Local<f32>,
) {
    let day = smoothstep(-0.12, 0.22, sun_dir.0.y);
    let glow = 0.05 + (1.0 - day) * 0.75;
    if (glow - *last_glow).abs() < 0.01 {
        return;
    }
    *last_glow = glow;
    for mat in [
        &assets.arma_eye_mat,
        &assets.sable_eye_mat,
        &assets.thal_eye_mat,
    ] {
        if let Some(mut m) = mats.get_mut(mat) {
            let base = m.emissive;
            let lum = (base.red + base.green + base.blue).max(0.001);
            m.emissive = base * (glow * 1.2 / lum * 0.35 + 0.65);
        }
    }
}

// ==================== ПЛАГИН ====================

pub struct CreaturePlugin;

impl Plugin for CreaturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveHerds>()
            .init_resource::<ObstacleGrid>()
            .add_systems(Startup, setup_fauna_assets)
            .add_systems(
                Update,
                (
                    build_obstacle_grid,
                    fauna_manager,
                    fauna_ai,
                    fauna_anim,
                    update_eyeshine,
                )
                    .chain()
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
