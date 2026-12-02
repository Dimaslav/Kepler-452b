//! Скаттеринг ресурсов вокруг игрока: трава, камни, ветки.
//!
//! Раз в `SPAWN_INTERVAL` секунд проходит 7×7 ячеек 30×30 м вокруг
//! игрока. Каждая ячейка обрабатывается один раз — детерминированно
//! по hash(cx, cz) решаем, что там лежит, и спавним `WorldItem`.
//! Дальше `inventory::pickup_system` сам подберёт, когда игрок
//! подойдёт.
//!
//! Цвета предметов — `graphics::palette::gathering`.

use std::collections::HashSet;

use bevy::prelude::*;

use crate::graphics::palette::gathering as gpal;
use crate::inventory::{ItemKind, WorldItem};
use crate::player::Player;
use crate::state::GameState;
use crate::vegetation_shapes::hash2;
use crate::world::{Biome, WorldMap};

// ==================== ТЮНИНГ ====================

const CELL: f32 = 30.0;
const SPAWN_INTERVAL: f32 = 0.6;
const SPAWN_RADIUS: i32 = 3;

const PICKUP_RADIUS: f32 = 1.6;
const SPAWN_DELAY: f32 = 0.25;

// ==================== РЕСУРСЫ ====================

#[derive(Resource, Default)]
struct ScatterState {
    cells: HashSet<IVec2>,
}

#[derive(Resource)]
struct GatherAssets {
    grass_mesh: Handle<Mesh>,
    grass_mat: Handle<StandardMaterial>,
    stone_mesh: Handle<Mesh>,
    stone_mat: Handle<StandardMaterial>,
    branch_mesh: Handle<Mesh>,
    branch_mat: Handle<StandardMaterial>,
}

#[inline]
fn c3(v: Vec3) -> Color {
    Color::srgb(v.x, v.y, v.z)
}

fn setup_gather_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let grass_mesh = meshes.add(Sphere::new(0.18).mesh().ico(1).unwrap());
    let grass_mat = materials.add(StandardMaterial {
        base_color: c3(gpal::GRASS_ITEM),
        perceptual_roughness: 0.9,
        ..default()
    });

    let stone_mesh = meshes.add(Sphere::new(0.20).mesh().ico(1).unwrap());
    let stone_mat = materials.add(StandardMaterial {
        base_color: c3(gpal::STONE_ITEM),
        perceptual_roughness: 0.95,
        ..default()
    });

    let branch_mesh = meshes.add(Cuboid::new(0.9, 0.06, 0.06));
    let branch_mat = materials.add(StandardMaterial {
        base_color: c3(gpal::BRANCH_ITEM),
        perceptual_roughness: 0.95,
        ..default()
    });

    commands.insert_resource(GatherAssets {
        grass_mesh,
        grass_mat,
        stone_mesh,
        stone_mat,
        branch_mesh,
        branch_mat,
    });
}

// ==================== СПАВНЕР ====================

#[allow(clippy::too_many_arguments)]
fn scatter_resources(
    time: Res<Time>,
    player_q: Query<&Transform, With<Player>>,
    map: Res<WorldMap>,
    assets: Res<GatherAssets>,
    mut state: ResMut<ScatterState>,
    mut commands: Commands,
    mut timer: Local<f32>,
) {
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }
    *timer = SPAWN_INTERVAL;

    let Ok(pt) = player_q.single() else { return };
    let px = pt.translation.x;
    let pz = pt.translation.z;
    let pcx = (px / CELL).floor() as i32;
    let pcz = (pz / CELL).floor() as i32;

    for dz in -SPAWN_RADIUS..=SPAWN_RADIUS {
        for dx in -SPAWN_RADIUS..=SPAWN_RADIUS {
            let cx = pcx + dx;
            let cz = pcz + dz;
            let key = IVec2::new(cx, cz);
            if state.cells.contains(&key) {
                continue;
            }
            state.cells.insert(key);

            let center_x = (cx as f32 + 0.5) * CELL;
            let center_z = (cz as f32 + 0.5) * CELL;
            let s = map.sample(center_x, center_z);

            if s.has_water() {
                continue;
            }

            // --- Трава: где влажно и не холодно ---
            if s.moisture > 0.25 && s.temperature > -2.0 {
                let n = 1 + (hash2(cx, cz, 0x1001) * 3.0) as u32;
                spawn_items(
                    &mut commands,
                    &assets.grass_mesh,
                    &assets.grass_mat,
                    ItemKind::Grass,
                    center_x,
                    center_z,
                    n,
                    0.35,
                    &map,
                    0x1100,
                );
            }

            // --- Камни: в горах, каньонах, снегу, ИЛИ изредка везде ---
            let stone_zone = matches!(s.biome, Biome::Mountain | Biome::Canyon | Biome::SnowPeaks)
                || s.elevation > 150.0
                || hash2(cx, cz, 0x2001) < 0.18;
            if stone_zone {
                let n = 1 + (hash2(cx, cz, 0x2002) * 2.5) as u32;
                spawn_items(
                    &mut commands,
                    &assets.stone_mesh,
                    &assets.stone_mat,
                    ItemKind::Stone,
                    center_x,
                    center_z,
                    n,
                    0.45,
                    &map,
                    0x2100,
                );
            }

            // --- Ветки: под пологом леса ---
            let branch_zone = matches!(s.biome, Biome::Forest | Biome::Rainforest | Biome::Taiga)
                || (s.moisture > 0.5 && s.temperature > 0.0);
            if branch_zone {
                let n = 1 + (hash2(cx, cz, 0x3001) * 3.0) as u32;
                spawn_items(
                    &mut commands,
                    &assets.branch_mesh,
                    &assets.branch_mat,
                    ItemKind::Branch,
                    center_x,
                    center_z,
                    n,
                    0.55,
                    &map,
                    0x3100,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_items(
    commands: &mut Commands,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    kind: ItemKind,
    center_x: f32,
    center_z: f32,
    n: u32,
    spread: f32,
    map: &WorldMap,
    seed: u32,
) {
    for i in 0..n {
        let ox = (hash2(0, i as i32, seed ^ 0xA1) - 0.5) * CELL * spread;
        let oz = (hash2(i as i32, 0, seed ^ 0xB2) - 0.5) * CELL * spread;
        let x = center_x + ox;
        let z = center_z + oz;

        let s = map.sample(x, z);
        if s.has_water() {
            continue;
        }
        let y = s.elevation + 0.15;

        let yaw = hash2(i as i32, i as i32, seed ^ 0xC3) * std::f32::consts::TAU;

        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(yaw)),
            WorldItem {
                kind,
                amount: 1,
                pickup_radius: PICKUP_RADIUS,
                spawn_delay: SPAWN_DELAY,
            },
        ));
    }
}

// ==================== ОЧИСТКА ====================

fn reset_scatter_on_menu(mut state: ResMut<ScatterState>) {
    state.cells.clear();
}

// ==================== ПЛАГИН ====================

pub struct GatheringPlugin;

impl Plugin for GatheringPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ScatterState>()
            .add_systems(Startup, setup_gather_assets)
            .add_systems(
                Update,
                scatter_resources.run_if(in_state(GameState::Playing)),
            )
            .add_systems(OnEnter(GameState::MainMenu), reset_scatter_on_menu);
    }
}
