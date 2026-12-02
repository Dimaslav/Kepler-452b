//! Мелкая флора, камни, debris. Все spawn-функции возвращают Entity.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::player::SolidCollider;
use crate::vegetation_shapes::hash2;

use super::presets::VegPresets;
use super::{InChunk, LodCull, WindSway};

pub(super) const BUSH_LOD_DIST: f32 = 110.0;
pub(super) const ROSETTE_LOD_DIST: f32 = 90.0;
pub(super) const PAD_LOD_DIST: f32 = 140.0;
pub(super) const FUNGUS_LOD_DIST: f32 = 70.0;

pub(super) fn spawn_cushion(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    scale: f32,
    phase: f32,
) -> Entity {
    commands
        .spawn((
            Mesh3d(presets.cushion_mesh.clone()),
            MeshMaterial3d(presets.cushion_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            WindSway {
                phase,
                strength: 0.008,
                base_yaw: yaw,
                layer: 1,
            },
            LodCull {
                radius: BUSH_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id()
}

pub(super) fn spawn_succulent(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    scale: f32,
) -> Entity {
    commands
        .spawn((
            Mesh3d(presets.succulent_mesh.clone()),
            MeshMaterial3d(presets.succulent_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            LodCull {
                radius: BUSH_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id()
}

pub(super) fn spawn_glowbush(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    scale: f32,
    phase: f32,
) -> Entity {
    commands
        .spawn((
            Mesh3d(presets.glowbush_mesh.clone()),
            MeshMaterial3d(presets.glowbush_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            WindSway {
                phase,
                strength: 0.010,
                base_yaw: yaw,
                layer: 1,
            },
            LodCull {
                radius: BUSH_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id()
}

pub(super) fn spawn_rosette(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    scale: f32,
) -> Entity {
    commands
        .spawn((
            Mesh3d(presets.rosette_mesh.clone()),
            MeshMaterial3d(presets.rosette_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(scale, scale * 0.35, scale)),
            LodCull {
                radius: ROSETTE_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id()
}

pub(super) fn spawn_pad(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    scale: f32,
    yaw: f32,
    phase: f32,
) -> Entity {
    commands
        .spawn((
            Mesh3d(presets.pad_mesh.clone()),
            MeshMaterial3d(presets.pad_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(scale, 1.0, scale)),
            WindSway {
                phase,
                strength: 0.012,
                base_yaw: yaw,
                layer: 1,
            },
            LodCull {
                radius: PAD_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id()
}

// ==================== ПАПОРОТНИК (NEW) ====================

/// Кластер из 5–6 «листьев» папоротника, наклонённых наружу и вниз.
/// Даёт «лесной» подлесок высотой ~0.7–1.0 м.
pub(super) fn spawn_fern(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    scale: f32,
    phase: f32,
) -> Entity {
    let fronds = 5u32;

    let root = commands
        .spawn((
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            WindSway {
                phase,
                strength: 0.014,
                base_yaw: yaw,
                layer: 2,
            },
            LodCull {
                radius: BUSH_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id();

    commands.entity(root).with_children(|c| {
        for k in 0..fronds {
            let a =
                k as f32 / fronds as f32 * std::f32::consts::TAU + (k as f32 * 0.7).fract() * 0.4;
            // Наклон наружу ~30–45°: папоротник «раскрывается».
            let tilt = 0.55 + (k as f32 * 1.3).fract() * 0.25;
            c.spawn((
                Mesh3d(presets.fern_mesh.clone()),
                MeshMaterial3d(presets.fern_mat.clone()),
                Transform::from_rotation(Quat::from_rotation_y(a) * Quat::from_rotation_x(tilt)),
            ));
        }
    });

    root
}

// ==================== ГРИБЫ ====================

pub(super) fn spawn_chem_fungus(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    scale: f32,
) -> [Entity; 2] {
    let stem = commands
        .spawn((
            Mesh3d(presets.chem_stem_mesh.clone()),
            MeshMaterial3d(presets.chem_stem_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * (0.25 * scale))
                .with_scale(Vec3::splat(scale)),
            LodCull {
                radius: FUNGUS_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id();
    let cap = commands
        .spawn((
            Mesh3d(presets.chem_cap_mesh.clone()),
            MeshMaterial3d(presets.chem_cap_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * (0.52 * scale)).with_scale(Vec3::new(
                scale,
                scale * 0.6,
                scale,
            )),
            LodCull {
                radius: FUNGUS_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id();
    [stem, cap]
}

pub(super) fn spawn_lumi_fungus(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    scale: f32,
) -> [Entity; 2] {
    let stem = commands
        .spawn((
            Mesh3d(presets.lumi_stem_mesh.clone()),
            MeshMaterial3d(presets.lumi_stem_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * (0.12 * scale))
                .with_scale(Vec3::splat(scale)),
            LodCull {
                radius: FUNGUS_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id();
    let cap = commands
        .spawn((
            Mesh3d(presets.lumi_cap_mesh.clone()),
            MeshMaterial3d(presets.lumi_cap_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * (0.27 * scale)).with_scale(Vec3::new(
                scale,
                scale * 0.65,
                scale,
            )),
            LodCull {
                radius: FUNGUS_LOD_DIST,
            },
            NotShadowCaster,
            InChunk,
        ))
        .id();
    [stem, cap]
}

// ==================== КАМНИ ====================

pub(super) fn spawn_rock(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    cell: IVec2,
    alpine: bool,
) -> Entity {
    let size_roll = hash2(cell.x, cell.y, 0x0CCA);
    let size_factor = hash2(cell.x, cell.y, 0x0CC9);
    let base = if size_roll < 0.60 {
        0.18 + size_factor * 0.30
    } else if size_roll < 0.90 {
        0.48 + size_factor * 0.45
    } else {
        0.93 + size_factor * 0.85
    };
    let base = if alpine { base * 1.25 } else { base };

    let sx = base * (0.75 + hash2(cell.x, cell.y, 0x0CCB) * 0.55);
    let sy = base * (0.55 + hash2(cell.x, cell.y, 0x0CCC) * 0.45);
    let sz = base * (0.75 + hash2(cell.x, cell.y, 0x0CCD) * 0.55);

    let yaw = hash2(cell.x, cell.y, 0x0CC6) * std::f32::consts::TAU;
    let tilt_x = (hash2(cell.x, cell.y, 0x0CCE) - 0.5) * 0.7;
    let tilt_z = (hash2(cell.x, cell.y, 0x0CCF) - 0.5) * 0.7;
    let rot = Quat::from_euler(EulerRot::YXZ, yaw, tilt_x, tilt_z);

    let sink = sy * 0.15;

    let variant = (hash2(cell.x, cell.y, 0x0CC8) * 3.0) as u8;
    let mesh = match variant % 3 {
        0 => &presets.rock_mesh_a,
        1 => &presets.rock_mesh_b,
        _ => &presets.rock_mesh_c,
    };

    let mut entity = commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(presets.rock_mat.clone()),
        Transform {
            translation: pos - Vec3::Y * sink,
            rotation: rot,
            scale: Vec3::new(sx, sy, sz),
        },
        NotShadowCaster,
        InChunk,
    ));

    if base > 0.55 {
        let r = sx.max(sz) * 0.55;
        entity.insert(SolidCollider { radius: r });
    }

    entity.id()
}

// ==================== DEBRIS ====================

pub(super) fn spawn_fallen_trunk(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    variant: u8,
    scale: f32,
) -> Entity {
    let mesh = if variant % 2 == 0 {
        presets.fallen_trunk_a.clone()
    } else {
        presets.fallen_trunk_b.clone()
    };
    commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(presets.deadwood_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * 0.2)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            NotShadowCaster,
            InChunk,
        ))
        .id()
}

pub(super) fn spawn_stump(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    scale: f32,
) -> Entity {
    commands
        .spawn((
            Mesh3d(presets.stump_mesh.clone()),
            MeshMaterial3d(presets.deadwood_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            NotShadowCaster,
            InChunk,
        ))
        .id()
}

pub(super) fn spawn_root_arc(
    commands: &mut Commands,
    presets: &VegPresets,
    pos: Vec3,
    yaw: f32,
    scale: f32,
) -> Entity {
    commands
        .spawn((
            Mesh3d(presets.root_arc_mesh.clone()),
            MeshMaterial3d(presets.deadwood_mat.clone()),
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            NotShadowCaster,
            InChunk,
        ))
        .id()
}
