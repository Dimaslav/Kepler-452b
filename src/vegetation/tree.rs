use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use crate::player::SolidCollider;
use crate::vegetation_shapes as shapes;
use crate::woodcutting::Choppable;

use super::presets::VegPresets;
use super::species::TreeSpecies;
use super::tuning::{BranchTuning, SpeciesTuning, TreeTuning};
use super::{CrownRoot, InChunk, WindSway};

pub(super) const TREE_VISUAL_SCALE: f32 = 1.3;

/// Пороговые расстояния LOD (м).
pub(super) const TREE_LOD_DIST_0: f32 = 55.0;
pub(super) const TREE_LOD_DIST_1: f32 = 130.0;
pub(super) const TREE_LOD_DIST_2: f32 = 240.0;

const LOD_SWAP_INTERVAL: f32 = 0.3;

const TAU: f32 = std::f32::consts::TAU;
const TRUNK_VARIANTS: u8 = 4;

// ==================== MESH CACHE ====================

/// Кэш мешей ствола по (species, variant, lod).
#[derive(Resource, Default)]
pub struct TreeMeshCache {
    cache: std::collections::HashMap<(u8, u8, u8), Handle<Mesh>>,
}

impl TreeMeshCache {
    pub(super) fn get_or_build(
        &mut self,
        meshes: &mut Assets<Mesh>,
        species: TreeSpecies,
        variant: u8,
        lod: u8,
        t: &SpeciesTuning,
    ) -> Handle<Mesh> {
        let species_id = species as u8;
        let variant = variant % TRUNK_VARIANTS;

        let key = (species_id, variant, lod);
        if let Some(h) = self.cache.get(&key) {
            return h.clone();
        }

        let seed = (species_id as u32).wrapping_mul(0x9E37_79B9)
            ^ (variant as u32).wrapping_mul(0x85EB_CA6B)
            ^ 0x1A2B_3C4D;

        let handle = build_trunk_and_branches(meshes, t, seed, lod);
        self.cache.insert(key, handle.clone());
        handle
    }
}

/// Строит ствол + ветви для конкретного LOD.
fn build_trunk_and_branches(
    meshes: &mut Assets<Mesh>,
    t: &SpeciesTuning,
    seed_u32: u32,
    lod: u8,
) -> Handle<Mesh> {
    let mut mb = shapes::MeshBuilder::new();

    let (r_seg, v_seg) = match lod {
        0 => (t.trunk.radial_segments, t.trunk.vertical_segments),
        1 => (
            ((t.trunk.radial_segments as f32 * 0.6).round() as usize).max(5),
            ((t.trunk.vertical_segments as f32 * 0.6).round() as usize).max(3),
        ),
        _ => (5, 3),
    };

    let trunk_params = shapes::TrunkParams {
        height: t.trunk.height,
        base_radius: t.trunk.base_radius,
        top_radius: t.trunk.top_radius,
        radial_segments: r_seg,
        vertical_segments: v_seg,
        taper_power: t.trunk.taper_power,
        bend: t.trunk.bend,
        bend_frequency: t.trunk.bend_frequency,
        radius_noise: if lod == 0 { t.trunk.radius_noise } else { 0.0 },
        twist: t.trunk.twist,
        flare_radius: t.trunk.flare_radius,
        flare_height: t.trunk.flare_height,
        seed: seed_u32,
    };
    shapes::segmented_trunk_into(&mut mb, &trunk_params);

    if lod <= 1 {
        if let Some(rt) = &t.roots {
            let root_params = shapes::RootParams {
                count: rt.count,
                length: rt.length,
                width: rt.width,
                height: rt.height,
                droop: rt.droop,
                seed: seed_u32 ^ 0x1A2B,
            };
            shapes::buttress_roots_into(&mut mb, &root_params, t.trunk.base_radius);
        }
    }

    if let Some(bt) = &t.branches {
        let bt_lod = match lod {
            0 => bt.clone(),
            1 => BranchTuning {
                sub_count: 0,
                sub_length: 0.0,
                sub_base_radius: 0.0,
                sub_tip_radius: 0.0,
                radial_segments: bt.radial_segments.saturating_sub(4).max(4),
                vertical_segments: bt.vertical_segments.saturating_sub(2).max(2),
                ..bt.clone()
            },
            _ => BranchTuning {
                tier_count: bt.tier_count.min(2).max(1),
                per_tier: bt.per_tier.min(3).max(1),
                sub_count: 0,
                sub_length: 0.0,
                sub_base_radius: 0.0,
                sub_tip_radius: 0.0,
                radial_segments: 3,
                vertical_segments: 2,
                ..bt.clone()
            },
        };
        let _ = generate_branches(
            &mut mb,
            t.trunk.height,
            t.trunk.top_radius,
            &bt_lod,
            seed_u32,
        );
    }

    meshes.add(mb.build())
}

// ==================== ХЕЛПЕРЫ ====================

#[derive(Clone)]
struct TreeKid {
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    xf: Transform,
}

fn push_kid(
    kids: &mut Vec<TreeKid>,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    xf: Transform,
) {
    kids.push(TreeKid {
        mesh: mesh.clone(),
        mat: mat.clone(),
        xf,
    });
}

fn push_disc(
    kids: &mut Vec<TreeKid>,
    mesh: &Handle<Mesh>,
    mat: &Handle<StandardMaterial>,
    jitter_seed: f32,
    center: Vec3,
    s: f32,
    k: u32,
    flatten: f32,
) {
    let jx = (jitter_hash(jitter_seed, k) - 0.5) * 1.0;
    let jz = (jitter_hash(jitter_seed, k + 1) - 0.5) * 1.0;
    let jyaw = jitter_hash(jitter_seed, k + 2) * TAU;
    push_kid(
        kids,
        mesh,
        mat,
        Transform {
            translation: center + Vec3::new(jx, 0.0, jz),
            rotation: Quat::from_rotation_y(jyaw),
            scale: Vec3::new(s, s * flatten, s),
        },
    );
}

pub(super) fn jitter_hash(seed: f32, k: u32) -> f32 {
    let mut h = seed.to_bits().wrapping_mul(0x9E37_79B1);
    h = h.wrapping_add(k.wrapping_mul(0x85EB_CA6B));
    h ^= h.rotate_left(13);
    h = h.wrapping_mul(0xC2B2_AE35);
    (h >> 8) as f32 / 16_777_216.0
}

#[inline]
fn hash01(seed: u32, n: u32) -> f32 {
    let mut h = seed
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(n.wrapping_mul(0x85EB_CA6B));
    h ^= h.rotate_left(13);
    h = h.wrapping_mul(0xC2B2_AE35);
    (h >> 8) as f32 / 16_777_216.0
}

fn pick_leaves_mat(presets: &VegPresets, seed: u32, idx: u32) -> &Handle<StandardMaterial> {
    let r = hash01(seed, idx.wrapping_mul(31).wrapping_add(3));
    if r < 0.15 {
        &presets.leaves_mat_light
    } else if r < 0.35 {
        &presets.leaves_mat_warm
    } else if r < 0.55 {
        &presets.leaves_mat_dark
    } else if r < 0.80 {
        &presets.leaves_mat
    } else {
        &presets.leaves_mat_normal
    }
}

// ==================== ВЕТВИ ====================

struct BranchTip {
    pos: Vec3,
    dir: Vec3,
    scale: f32,
}

#[allow(clippy::too_many_arguments)]
fn add_branch_to_mb(
    mb: &mut shapes::MeshBuilder,
    start: Vec3,
    dir: Vec3,
    length: f32,
    base_r: f32,
    tip_r: f32,
    bend_up: f32,
    bend_side: Vec3,
    bend_side_amount: f32,
    segments: usize,
    sides: usize,
    color_base: [f32; 4],
    color_top: [f32; 4],
) -> Vec3 {
    let segments = segments.max(2);
    let sides = sides.max(3);

    let mut prev_p = start;
    let mut prev_r = base_r;
    let mut prev_v = 0.0;

    let up = Vec3::Y;

    for k in 1..=segments {
        let t = k as f32 / segments as f32;
        let pos = start
            + dir * (length * t)
            + up * (bend_up * length * t * t)
            + bend_side * (bend_side_amount * length * t * t);

        let r = base_r + (tip_r - base_r) * t;
        let v = (length * t) / 4.0;

        let col_top_t = [
            color_base[0] + (color_top[0] - color_base[0]) * t,
            color_base[1] + (color_top[1] - color_base[1]) * t,
            color_base[2] + (color_top[2] - color_base[2]) * t,
            1.0,
        ];

        mb.add_cylinder_segment(
            prev_p, pos, prev_r, r, sides, prev_v, v, color_base, col_top_t,
        );

        prev_p = pos;
        prev_r = r;
        prev_v = v;
    }

    prev_p
}

fn generate_branches(
    mb: &mut shapes::MeshBuilder,
    trunk_height: f32,
    trunk_top_radius: f32,
    bt: &BranchTuning,
    seed: u32,
) -> Vec<BranchTip> {
    let mut tips: Vec<BranchTip> = Vec::new();

    let tiers = bt.tier_count.max(1);
    let per_tier = bt.per_tier.max(1);

    for tier in 0..tiers {
        let tier_t = if tiers > 1 {
            tier as f32 / (tiers - 1) as f32
        } else {
            0.0
        };

        let height_frac =
            bt.first_tier_height + (bt.last_tier_height - bt.first_tier_height) * tier_t;
        let tier_y = trunk_height * height_frac;

        let tier_len = bt.first_tier_length + (bt.last_tier_length - bt.first_tier_length) * tier_t;

        let tier_r_base = bt.base_radius * (1.0 - tier_t * 0.4);
        let tier_r_tip = bt.tip_radius * (1.0 - tier_t * 0.3);

        let phase = bt.phase_offset + tier as f32 * 0.6;

        for k in 0..per_tier {
            let jitter = (hash01(seed, tier * 17 + k) - 0.5) * bt.angle_jitter;
            let angle = k as f32 / per_tier as f32 * TAU + phase + jitter;

            let dir_h = Vec3::new(angle.cos(), 0.0, angle.sin());
            let dir = (dir_h * (1.0 - bt.spread) + Vec3::Y * bt.spread).normalize_or_zero();
            let perp = Vec3::new(-dir_h.z, 0.0, dir_h.x);

            let len = tier_len * (0.85 + hash01(seed, tier * 31 + k + 500) * 0.3);

            let start = Vec3::new(0.0, tier_y, 0.0) + dir_h * (trunk_top_radius * 0.4);

            let tip = add_branch_to_mb(
                mb,
                start,
                dir,
                len,
                tier_r_base,
                tier_r_tip,
                bt.curve_up,
                perp,
                bt.bend_side_amount,
                bt.vertical_segments,
                bt.radial_segments,
                [0.30, 0.22, 0.18, 1.0],
                [0.42, 0.34, 0.28, 1.0],
            );

            let tier_scale = tier_len / bt.first_tier_length.max(0.1);
            tips.push(BranchTip {
                pos: tip,
                dir: dir.normalize_or_zero(),
                scale: tier_scale,
            });

            for s in 0..bt.sub_count {
                let s_idx = tier * 41 + k * 7 + s;
                let sub_angle = angle
                    + (s as f32 - (bt.sub_count as f32 - 1.0) * 0.5) * 0.5
                    + (hash01(seed, s_idx) - 0.5) * 0.4;
                let sub_dir_h = Vec3::new(sub_angle.cos(), 0.0, sub_angle.sin());
                let sub_spread = (bt.spread * 1.2).min(1.0);
                let sub_dir =
                    (sub_dir_h * (1.0 - sub_spread) + Vec3::Y * sub_spread).normalize_or_zero();
                let sub_perp = Vec3::new(-sub_dir_h.z, 0.0, sub_dir_h.x);

                let attach_t = 0.55;
                let attach = start
                    + dir * (len * attach_t)
                    + Vec3::Y * (bt.curve_up * len * attach_t * attach_t);

                let sub_len = bt.sub_length * (0.85 + hash01(seed, s_idx + 900) * 0.35);

                let sub_tip = add_branch_to_mb(
                    mb,
                    attach,
                    sub_dir,
                    sub_len,
                    bt.sub_base_radius,
                    bt.sub_tip_radius,
                    bt.curve_up * 0.6,
                    sub_perp,
                    bt.bend_side_amount * 0.5,
                    bt.vertical_segments.saturating_sub(1).max(2),
                    bt.radial_segments.saturating_sub(2).max(4),
                    [0.28, 0.20, 0.16, 1.0],
                    [0.38, 0.30, 0.24, 1.0],
                );

                tips.push(BranchTip {
                    pos: sub_tip,
                    dir: sub_dir.normalize_or_zero(),
                    scale: 0.6,
                });
            }
        }
    }

    tips
}

fn generate_branch_tips_only(t: &SpeciesTuning, seed_u32: u32) -> Vec<BranchTip> {
    let Some(bt) = &t.branches else {
        return Vec::new();
    };
    let mut dummy = shapes::MeshBuilder::new();
    generate_branches(&mut dummy, t.trunk.height, t.trunk.top_radius, bt, seed_u32)
}

// ==================== LOD КОМПОНЕНТЫ ====================

/// Корень дерева с LOD-состоянием.
#[derive(Component)]
pub struct TreeLodRoot {
    pub species: TreeSpecies,
    pub variant: u8,
    pub current_lod: u8,
}

/// Маркер ствола (меняем Mesh3d при переключении LOD).
#[derive(Component)]
pub struct TreeTrunk;

/// Слот кроны: 0, 1, 2. Ровно один активен.
#[derive(Component, Clone, Copy)]
pub struct CrownSlot(pub u8);

// ==================== КРОНА ====================

fn build_crown_kids(
    species: TreeSpecies,
    branch_tips: &[BranchTip],
    presets: &VegPresets,
    t: &SpeciesTuning,
    seed_u32: u32,
    jitter_seed: f32,
) -> Vec<TreeKid> {
    let mut crown_kids: Vec<TreeKid> = Vec::new();

    match species {
        TreeSpecies::Quercus => {
            if !branch_tips.is_empty() {
                for (i, tip) in branch_tips.iter().enumerate() {
                    let dir = tip.dir.normalize_or_zero();
                    let n_sub = 3u32;
                    for s in 0..n_sub {
                        let hs = hash01(seed_u32, i as u32 * 11 + s + 400);
                        let hs2 = hash01(seed_u32, i as u32 * 11 + s + 700);
                        let hs3 = hash01(seed_u32, i as u32 * 11 + s + 1100);

                        let along = (s as f32 - 1.0) * 0.45 * tip.scale;
                        let side_dir =
                            Vec3::new(hs - 0.5, (hs2 - 0.5) * 0.7, hs3 - 0.5).normalize_or_zero();

                        let offset = dir * along + side_dir * 0.85;
                        let world = tip.pos + offset;

                        let s_size = t.foliage_radius * tip.scale * (0.45 + hs * 0.40);
                        let flat = 0.80 + hs2 * 0.20;

                        let blob = if (i + s as usize) % 2 == 0 {
                            &presets.foliage_blob_lo
                        } else {
                            &presets.foliage_blob_hi
                        };

                        push_kid(
                            &mut crown_kids,
                            blob,
                            pick_leaves_mat(presets, seed_u32, i as u32 + s * 3),
                            Transform {
                                translation: world,
                                rotation: Quat::from_rotation_y(hs * TAU),
                                scale: Vec3::new(s_size, s_size * flat, s_size),
                            },
                        );
                    }
                }
            }
            if crown_kids.is_empty() {
                let n_clusters = t.crown_clusters.max(8);
                let crown_base = t.trunk.height * 0.78;
                let crown_span = t.trunk.height * 0.38;
                for k in 0..n_clusters {
                    let a = jitter_hash(jitter_seed, k) * TAU;
                    let radius = 0.45 + jitter_hash(jitter_seed, 20 + k) * 1.6;
                    let y = crown_base + jitter_hash(jitter_seed, 40 + k) * crown_span;
                    let blob = if k % 2 == 0 {
                        &presets.foliage_blob_lo
                    } else {
                        &presets.foliage_blob_hi
                    };
                    let s = t.foliage_radius * (0.55 + jitter_hash(jitter_seed, 60 + k) * 0.6);
                    push_disc(
                        &mut crown_kids,
                        blob,
                        &presets.leaves_mat,
                        jitter_seed,
                        Vec3::new(a.cos() * radius, y, a.sin() * radius),
                        s,
                        20 + k,
                        t.crown_flatten,
                    );
                }
            }
        }
        TreeSpecies::Pinus => {
            for (i, tip) in branch_tips.iter().enumerate() {
                let s = t.foliage_radius * (0.55 + tip.scale * 0.30);
                let rot = if tip.dir.length_squared() > 0.1 {
                    Quat::from_rotation_arc(Vec3::Y, tip.dir.normalize())
                } else {
                    Quat::IDENTITY
                };
                for k in 0..3u32 {
                    let hs = hash01(seed_u32, i as u32 * 5 + k + 200);
                    let lateral =
                        Vec3::new(hs - 0.5, 0.0, (hs * 1.7).fract() - 0.5) * tip.scale * 0.8;
                    let cone = if (i + k as usize) % 2 == 0 {
                        &presets.foliage_cone_hi
                    } else {
                        &presets.foliage_cone_lo
                    };
                    push_kid(
                        &mut crown_kids,
                        cone,
                        pick_leaves_mat(presets, seed_u32, i as u32 + k + 100),
                        Transform {
                            translation: tip.pos + lateral,
                            rotation: rot,
                            scale: Vec3::new(
                                s * (0.55 + hs * 0.35),
                                s * (0.45 + hs * 0.25),
                                s * (0.55 + hs * 0.35),
                            ),
                        },
                    );
                }
            }
            push_kid(
                &mut crown_kids,
                &presets.foliage_cone_hi,
                pick_leaves_mat(presets, seed_u32, 999),
                Transform {
                    translation: Vec3::new(0.0, t.trunk.height * 1.02, 0.0),
                    rotation: Quat::IDENTITY,
                    scale: Vec3::splat(t.foliage_small_radius * 0.55),
                },
            );
        }
        TreeSpecies::Betula => {
            for (i, tip) in branch_tips.iter().enumerate() {
                for k in 0..4u32 {
                    let hs = hash01(seed_u32, i as u32 * 7 + k + 300);
                    let hs2 = hash01(seed_u32, i as u32 * 7 + k + 800);
                    let side =
                        Vec3::new(hs - 0.5, (hs2 - 0.5) * 0.5, (hs * 1.3).fract() - 0.5) * 0.9;
                    let s = t.foliage_radius * tip.scale.max(0.6) * (0.35 + hs * 0.30);
                    let blob = if (i + k as usize) % 2 == 0 {
                        &presets.foliage_blob_lo
                    } else {
                        &presets.foliage_blob_hi
                    };
                    push_kid(
                        &mut crown_kids,
                        blob,
                        pick_leaves_mat(presets, seed_u32, i as u32 + k + 200),
                        Transform {
                            translation: tip.pos + side,
                            rotation: Quat::from_rotation_y(hs2 * TAU),
                            scale: Vec3::splat(s),
                        },
                    );
                }
            }
        }
        TreeSpecies::Palmus => {
            let n = t.frond_count.max(1);
            let top_y = t.trunk.height - 0.1;
            for k in 0..n {
                let a = k as f32 / n as f32 * TAU + (jitter_hash(jitter_seed, 10 + k) - 0.5) * 0.3;
                let frond_mesh = presets.foliage_blob_lo.clone();
                push_kid(
                    &mut crown_kids,
                    &frond_mesh,
                    pick_leaves_mat(presets, seed_u32, k + 300),
                    Transform {
                        translation: Vec3::Y * top_y,
                        rotation: Quat::from_rotation_y(a) * Quat::from_rotation_z(t.frond_droop),
                        scale: Vec3::splat(t.frond_length * 0.32),
                    },
                );
            }
        }
        TreeSpecies::Lithodendron => {
            for (i, tip) in branch_tips.iter().enumerate() {
                let s = t.foliage_radius * (0.75 + hash01(seed_u32, i as u32 + 400) * 0.3);
                push_kid(
                    &mut crown_kids,
                    &presets.foliage_blob_lo,
                    pick_leaves_mat(presets, seed_u32, i as u32 + 400),
                    Transform {
                        translation: tip.pos,
                        rotation: Quat::from_rotation_y(hash01(seed_u32, i as u32 + 900) * TAU),
                        scale: Vec3::new(s, s * t.crown_flatten, s),
                    },
                );
            }
            if crown_kids.is_empty() {
                let top_y = t.trunk.height * 0.85;
                push_disc(
                    &mut crown_kids,
                    &presets.foliage_blob_lo,
                    &presets.leaves_mat,
                    jitter_seed,
                    Vec3::new(0.0, top_y, 0.0),
                    t.foliage_radius,
                    20,
                    t.crown_flatten,
                );
            }
        }
        TreeSpecies::Fungodendron => {
            push_disc(
                &mut crown_kids,
                &presets.foliage_blob_lo,
                &presets.leaves_mat,
                jitter_seed,
                Vec3::new(0.0, t.trunk.height * 0.90, 0.0),
                t.foliage_radius,
                20,
                t.crown_flatten,
            );
            push_disc(
                &mut crown_kids,
                &presets.foliage_blob_hi,
                &presets.leaves_mat,
                jitter_seed,
                Vec3::new(0.0, t.trunk.height * 1.02, 0.0),
                t.foliage_small_radius,
                40,
                t.crown_flatten,
            );
        }
        TreeSpecies::Crystallophytum => {
            let n = t.blade_count.max(1);
            for k in 0..n {
                let a = k as f32 / n as f32 * TAU + (jitter_hash(jitter_seed, 50 + k) - 0.5) * 0.6;
                let tilt = (jitter_hash(jitter_seed, 60 + k) - 0.5) * 0.3;
                let dir = Vec3::new(a.cos(), 0.0, -a.sin());
                push_kid(
                    &mut crown_kids,
                    &presets.foliage_blob_hi,
                    pick_leaves_mat(presets, seed_u32, k + 500),
                    Transform {
                        translation: dir * 0.12 + Vec3::Y * (t.trunk.height * 0.95),
                        rotation: Quat::from_rotation_y(a) * Quat::from_rotation_z(-0.25 + tilt),
                        scale: Vec3::splat(
                            t.foliage_radius * (0.65 + jitter_hash(jitter_seed, 70 + k) * 0.4),
                        ),
                    },
                );
            }
        }
    }

    crown_kids
}

/// Подвыборка из полного crown_kids. Берём каждый `keep_one_of`-й.
fn subsample_crown(full: &[TreeKid], keep_one_of: usize) -> Vec<TreeKid> {
    if keep_one_of <= 1 || full.is_empty() {
        return full.to_vec();
    }
    full.iter().step_by(keep_one_of).cloned().collect()
}

// ==================== SPAWN CROWN SLOT ====================

fn spawn_crown_slot(
    commands: &mut Commands,
    root: Entity,
    kids: &[TreeKid],
    lod: u8,
    phase: f32,
    sway: f32,
) {
    let slot = commands
        .spawn((
            Transform::default(),
            if lod == 0 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
            WindSway {
                phase,
                strength: sway,
                base_yaw: 0.0,
                layer: 1,
            },
            CrownSlot(lod),
            CrownRoot,
            InChunk,
        ))
        .id();
    commands.entity(root).add_child(slot);

    for kid in kids {
        let mesh = kid.mesh.clone();
        let mat = kid.mat.clone();
        let xf = kid.xf;
        commands.entity(slot).with_children(|c| {
            c.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                xf,
                NotShadowCaster,
            ));
        });
    }
}

// ==================== SPAWN TREE ====================

#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_tree(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    cache: &mut TreeMeshCache,
    presets: &VegPresets,
    tuning: &TreeTuning,
    species: TreeSpecies,
    pos: Vec3,
    yaw: f32,
    age_scale: f32,
    phase: f32,
    jitter_seed: f32,
    _coord: IVec2,
) -> Entity {
    let t = species.tuning(tuning);

    let total_scale = age_scale * TREE_VISUAL_SCALE * t.species_scale * tuning.global_scale;
    let collider_radius = t.collider_radius * total_scale;
    let squeeze = t.width_squeeze;

    let total_trunk_h = t.trunk.height * total_scale;
    let total_trunk_r = (t.trunk.base_radius * total_scale * squeeze).max(0.35);
    let hp = 40.0 + total_trunk_h * 4.0;
    let log_yield = (2.0 + total_trunk_h / 2.5).clamp(2.0, 12.0) as u8;

    let seed_u32 = jitter_seed.to_bits();
    let variant = ((seed_u32 >> 24) & 0x03) as u8;

    let root = commands
        .spawn((
            Transform::from_translation(pos)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(
                    total_scale * squeeze,
                    total_scale,
                    total_scale * squeeze,
                )),
            Visibility::default(),
            SolidCollider {
                radius: collider_radius,
            },
            Choppable {
                trunk_height: total_trunk_h,
                trunk_radius: total_trunk_r,
                hp,
                max_hp: hp,
                log_yield,
            },
            TreeLodRoot {
                species,
                variant,
                current_lod: 0,
            },
            InChunk,
        ))
        .id();

    let trunk_lod0 = cache.get_or_build(meshes, species, variant, 0, t);
    let bark_mat = match species {
        TreeSpecies::Lithodendron => presets.bark_litho_mat.clone(),
        _ => presets.bark_mat.clone(),
    };
    commands.entity(root).with_children(|c| {
        c.spawn((
            Mesh3d(trunk_lod0),
            MeshMaterial3d(bark_mat),
            Transform::default(),
            TreeTrunk,
        ));
    });

    let variant_seed = (species as u32).wrapping_mul(0x9E37_79B9)
        ^ (variant as u32).wrapping_mul(0x85EB_CA6B)
        ^ 0x1A2B_3C4D;
    let branch_tips = generate_branch_tips_only(t, variant_seed);

    let full_crown = build_crown_kids(species, &branch_tips, presets, t, seed_u32, jitter_seed);

    let lod1_crown = subsample_crown(&full_crown, 2);
    let lod2_crown = subsample_crown(&full_crown, 6);

    spawn_crown_slot(commands, root, &full_crown, 0, phase, t.sway);
    spawn_crown_slot(commands, root, &lod1_crown, 1, phase, t.sway);
    spawn_crown_slot(commands, root, &lod2_crown, 2, phase, t.sway);

    root
}

// ==================== LOD SWAP ====================

#[allow(clippy::type_complexity)]
pub(super) fn tree_lod_swap(
    time: Res<Time>,
    player_q: Query<&GlobalTransform, (With<crate::player::Player>, Without<TreeLodRoot>)>,
    mut roots_q: Query<
        (&GlobalTransform, &mut TreeLodRoot, &Children),
        Without<crate::player::Player>,
    >,
    mut trunks_q: Query<&mut Mesh3d, With<TreeTrunk>>,
    mut slots_q: Query<(&CrownSlot, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: ResMut<TreeMeshCache>,
    tuning: Res<TreeTuning>,
    mut timer: Local<f32>,
) {
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }
    *timer = LOD_SWAP_INTERVAL;

    let Ok(pt) = player_q.single() else { return };
    let ppos = pt.translation();

    let d0 = TREE_LOD_DIST_0 * TREE_LOD_DIST_0;
    let d1 = TREE_LOD_DIST_1 * TREE_LOD_DIST_1;
    let _d2 = TREE_LOD_DIST_2 * TREE_LOD_DIST_2;

    for (gt, mut lod_root, children) in &mut roots_q {
        let d = gt.translation().distance_squared(ppos);
        let want_lod: u8 = if d <= d0 {
            0
        } else if d <= d1 {
            1
        } else {
            2
        };

        let changed = lod_root.current_lod != want_lod;
        if !changed {
            continue;
        }
        lod_root.current_lod = want_lod;

        let species = lod_root.species;
        let variant = lod_root.variant;
        let t = species.tuning(&tuning);

        for child in children.iter() {
            if let Ok(mut mesh) = trunks_q.get_mut(child) {
                let new_handle = cache.get_or_build(&mut meshes, species, variant, want_lod, t);
                mesh.0 = new_handle;
            }
            if let Ok((slot, mut vis)) = slots_q.get_mut(child) {
                *vis = if slot.0 == want_lod {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}
