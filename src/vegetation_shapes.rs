#![allow(dead_code)]
//! Процедурные меши для растительности и мелкой фауны.
//!
//! Все цвета, впекаемые в вершинные атрибуты (bark, branch, moss),
//! берутся из `graphics::palette::vegetation`. Это критично: материал
//! `bark_mat` домножается на vertex color, поэтому если хардкодить
//! тёмно-коричневый [0.32, 0.24, 0.20], ствол останется грязным
//! независимо от base_color материала.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, VertexAttributeValues};
use bevy::render::render_resource::PrimitiveTopology;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::graphics::palette::vegetation as vpal;

// ==================== ХЭШ ====================

static WORLD_HASH_SALT: AtomicU32 = AtomicU32::new(0);

pub fn set_world_hash_salt(salt: u32) {
    WORLD_HASH_SALT.store(salt, Ordering::Relaxed);
}

pub fn world_hash_salt() -> u32 {
    WORLD_HASH_SALT.load(Ordering::Relaxed)
}

pub fn hash2(x: i32, z: i32, seed: u32) -> f32 {
    let salt = WORLD_HASH_SALT.load(Ordering::Relaxed);
    let mut h: u32 = seed ^ salt;
    h = h.wrapping_mul(0x9E37_79B9);
    h ^= (x as u32).wrapping_mul(0x85EB_CA6B);
    h = h.rotate_left(13);
    h ^= (z as u32).wrapping_mul(0xC2B2_AE35);
    h = h.rotate_left(17);
    h = h.wrapping_mul(0x27D4_EB2F);
    (h as f32) / 4_294_967_296.0
}

fn hash3(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let h1 = hash2((x * 1000.0) as i32, (y * 1000.0) as i32, seed);
    let h2 = hash2((y * 1000.0) as i32, (z * 1000.0) as i32, seed ^ 0x5BD1_102B);
    let h3 = hash2((z * 1000.0) as i32, (x * 1000.0) as i32, seed ^ 0x1B56_C4E5);
    (h1 + h2 + h3) / 3.0
}

fn finish_mesh(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, indices: Vec<u32>) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

// ==================== NORMALS FROM FACES ====================

pub fn recompute_normals(mesh: &mut Mesh) {
    let positions: Vec<[f32; 3]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    if positions.is_empty() {
        return;
    }

    let indices: Vec<u32> = match mesh.indices() {
        Some(Indices::U32(v)) => v.clone(),
        Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
        None => (0..positions.len() as u32).collect(),
    };

    let mut acc: Vec<Vec3> = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let ia = tri[0] as usize;
        let ib = tri[1] as usize;
        let ic = tri[2] as usize;
        if ia >= positions.len() || ib >= positions.len() || ic >= positions.len() {
            continue;
        }
        let a = Vec3::from(positions[ia]);
        let b = Vec3::from(positions[ib]);
        let c = Vec3::from(positions[ic]);
        let n = (b - a).cross(c - a);
        acc[ia] += n;
        acc[ib] += n;
        acc[ic] += n;
    }

    let out: Vec<[f32; 3]> = acc
        .iter()
        .map(|n| {
            let nn = n.normalize_or_zero();
            if nn.length_squared() < 0.5 {
                [0.0, 1.0, 0.0]
            } else {
                [nn.x, nn.y, nn.z]
            }
        })
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, out);
}

// ==================== MESH BUILDER ====================

#[derive(Default)]
pub struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn push_vertex(&mut self, pos: [f32; 3], nrm: [f32; 3], uv: [f32; 2], col: [f32; 4]) -> u32 {
        let i = self.positions.len() as u32;
        self.positions.push(pos);
        self.normals.push(nrm);
        self.uvs.push(uv);
        self.colors.push(col);
        i
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    pub fn add_cylinder_segment(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        r0: f32,
        r1: f32,
        sides: usize,
        v0: f32,
        v1: f32,
        color_bottom: [f32; 4],
        color_top: [f32; 4],
    ) {
        if sides < 3 {
            return;
        }
        let axis = (p1 - p0).normalize_or_zero();
        if axis.length_squared() < 0.5 {
            return;
        }

        let up_ref = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let t1 = axis.cross(up_ref).normalize_or_zero();
        let t2 = axis.cross(t1).normalize_or_zero();

        let mut ring0 = Vec::with_capacity(sides + 1);
        let mut ring1 = Vec::with_capacity(sides + 1);

        for i in 0..=sides {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            let dir = t1 * a.cos() + t2 * a.sin();
            let n = dir;

            let pb = p0 + dir * r0;
            let pt = p1 + dir * r1;

            let u = i as f32 / sides as f32;

            let vb = self.push_vertex([pb.x, pb.y, pb.z], [n.x, n.y, n.z], [u, v0], color_bottom);
            let vt = self.push_vertex([pt.x, pt.y, pt.z], [n.x, n.y, n.z], [u, v1], color_top);
            ring0.push(vb);
            ring1.push(vt);
        }

        for i in 0..sides {
            let b0 = ring0[i];
            let b1 = ring0[i + 1];
            let t0 = ring1[i];
            let t1v = ring1[i + 1];
            self.tri(b0, b1, t0);
            self.tri(t0, b1, t1v);
        }
    }

    pub fn add_quad(
        &mut self,
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        p3: Vec3,
        uv0: [f32; 2],
        uv1: [f32; 2],
        uv2: [f32; 2],
        uv3: [f32; 2],
        col: [f32; 4],
        nudge_normal: Vec3,
    ) {
        let n = if nudge_normal.length_squared() > 0.01 {
            nudge_normal.normalize()
        } else {
            let e1 = p1 - p0;
            let e2 = p3 - p0;
            e1.cross(e2).normalize_or_zero()
        };
        let nn = [n.x, n.y, n.z];
        let a = self.push_vertex([p0.x, p0.y, p0.z], nn, uv0, col);
        let b = self.push_vertex([p1.x, p1.y, p1.z], nn, uv1, col);
        let c = self.push_vertex([p2.x, p2.y, p2.z], nn, uv2, col);
        let d = self.push_vertex([p3.x, p3.y, p3.z], nn, uv3, col);
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    pub fn build(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }

    pub fn vertex_count(&self) -> u32 {
        self.positions.len() as u32
    }

    pub fn push_index_public(&mut self, i: u32) {
        self.indices.push(i);
    }

    pub fn push_vertex_public(
        &mut self,
        pos: [f32; 3],
        nrm: [f32; 3],
        uv: [f32; 2],
        col: [f32; 4],
    ) -> u32 {
        self.push_vertex(pos, nrm, uv, col)
    }
}

// ==================== SEGMENTED TRUNK ====================

pub struct TrunkParams {
    pub height: f32,
    pub base_radius: f32,
    pub top_radius: f32,
    pub radial_segments: usize,
    pub vertical_segments: usize,
    pub taper_power: f32,
    pub bend: f32,
    pub bend_frequency: f32,
    pub radius_noise: f32,
    pub twist: f32,
    pub flare_radius: f32,
    pub flare_height: f32,
    pub seed: u32,
}

/// ВНИМАНИЕ: цвета `bark_base`/`bark_top` — это вершинные атрибуты,
/// которые домножаются на base_color_texture материала. Их значения
/// подобраны как АЛЬБЕДО (не финальный цвет), и синхронизированы с
/// `graphics::palette::vegetation::BARK_TRUNK_BASE/TOP`.
pub fn segmented_trunk_into(mb: &mut MeshBuilder, p: &TrunkParams) {
    let vs = p.vertical_segments.max(2);
    let rs = p.radial_segments.max(3);

    let phase = (p.seed & 0xFFFF) as f32 * 0.01;
    let phase2 = ((p.seed >> 8) & 0xFFFF) as f32 * 0.013;

    let bark_base = [
        vpal::BARK_TRUNK_BASE.x,
        vpal::BARK_TRUNK_BASE.y,
        vpal::BARK_TRUNK_BASE.z,
        1.0,
    ];
    let bark_top = [
        vpal::BARK_TRUNK_TOP.x,
        vpal::BARK_TRUNK_TOP.y,
        vpal::BARK_TRUNK_TOP.z,
        1.0,
    ];

    let mut prev_p = Vec3::ZERO;
    let mut prev_r = 0.0f32;
    let mut prev_v = 0.0f32;
    let mut prev_col = bark_base;

    let bark_tile_m = 4.0;

    for j in 0..=vs {
        let t = j as f32 / vs as f32;
        let y = t * p.height;

        let mut r = p.top_radius + (p.base_radius - p.top_radius) * (1.0 - t).powf(p.taper_power);

        if t < p.flare_height && p.flare_height > 0.001 {
            let ft = 1.0 - t / p.flare_height;
            r += p.flare_radius * ft * ft;
        }

        if p.radius_noise > 0.0001 {
            let n = hash3(j as f32 * 0.37, t * p.bend_frequency, p.height, p.seed) - 0.5;
            r *= 1.0 + n * 2.0 * p.radius_noise;
        }

        let bend_x = (t * p.bend_frequency + phase).sin() * p.bend * t * t;
        let bend_z = (t * p.bend_frequency * 0.73 + phase2).sin() * p.bend * t * t;

        let center = Vec3::new(bend_x, y, bend_z);

        let col = lerp_color(bark_base, bark_top, t);
        let v_coord = y / bark_tile_m;

        if j > 0 {
            let axis = (center - prev_p).normalize_or_zero();
            if axis.length_squared() < 0.5 {
                prev_p = center;
                prev_r = r;
                prev_col = col;
                prev_v = v_coord;
                continue;
            }
            draw_trunk_segment(
                mb, prev_p, center, prev_r, r, rs, prev_v, v_coord, prev_col, col, p.twist, t,
            );
        }

        prev_p = center;
        prev_r = r;
        prev_col = col;
        prev_v = v_coord;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_trunk_segment(
    mb: &mut MeshBuilder,
    p0: Vec3,
    p1: Vec3,
    r0: f32,
    r1: f32,
    sides: usize,
    v0: f32,
    v1: f32,
    col0: [f32; 4],
    col1: [f32; 4],
    twist_total: f32,
    t: f32,
) {
    let axis = (p1 - p0).normalize_or_zero();
    if axis.length_squared() < 0.5 {
        return;
    }
    let up_ref = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let t1 = axis.cross(up_ref).normalize_or_zero();
    let t2 = axis.cross(t1).normalize_or_zero();

    let twist_a = t * twist_total;

    let mut ring0 = Vec::with_capacity(sides + 1);
    let mut ring1 = Vec::with_capacity(sides + 1);

    for i in 0..=sides {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU + twist_a;
        let dir = t1 * a.cos() + t2 * a.sin();

        let pb = p0 + dir * r0;
        let pt = p1 + dir * r1;
        let u = i as f32 / sides as f32;

        let vb = mb.push_vertex_public([pb.x, pb.y, pb.z], [dir.x, dir.y, dir.z], [u, v0], col0);
        let vt = mb.push_vertex_public([pt.x, pt.y, pt.z], [dir.x, dir.y, dir.z], [u, v1], col1);
        ring0.push(vb);
        ring1.push(vt);
    }

    for i in 0..sides {
        let b0 = ring0[i];
        let b1 = ring0[i + 1];
        let t0 = ring1[i];
        let t1v = ring1[i + 1];
        mb.push_index_public(b0);
        mb.push_index_public(b1);
        mb.push_index_public(t0);
        mb.push_index_public(t0);
        mb.push_index_public(b1);
        mb.push_index_public(t1v);
    }
}

fn lerp_color(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

// ==================== BUTTRESS ROOTS ====================

pub struct RootParams {
    pub count: u32,
    pub length: f32,
    pub width: f32,
    pub height: f32,
    pub droop: f32,
    pub seed: u32,
}

pub fn buttress_roots_into(mb: &mut MeshBuilder, p: &RootParams, base_radius: f32) {
    if p.count == 0 || p.length < 0.01 {
        return;
    }
    let phase = (p.seed & 0xFFFF) as f32 * 0.013;

    // Цвет корней — из палитры.
    let bark = [vpal::BARK_ROOT.x, vpal::BARK_ROOT.y, vpal::BARK_ROOT.z, 1.0];

    for i in 0..p.count {
        let a = i as f32 / p.count as f32 * std::f32::consts::TAU + phase;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());

        let len_var = 0.75 + hash3(i as f32 * 0.7, 0.0, 0.0, p.seed) * 0.5;
        let len = p.length * len_var;
        let w = p.width * (0.8 + hash3(i as f32, 1.0, 0.0, p.seed) * 0.4);
        let h = p.height * (0.85 + hash3(i as f32, 2.0, 0.0, p.seed) * 0.3);

        let inner = dir * base_radius * 0.85;
        let outer = dir * (base_radius + len);

        let top_inner = Vec3::new(inner.x, h, inner.z);
        let top_outer = Vec3::new(outer.x, p.droop * h * 0.2, outer.z);

        let perp = Vec3::new(-dir.z, 0.0, dir.x) * (w * 0.5);
        let bl_a = Vec3::new(inner.x, 0.0, inner.z) + perp;
        let bl_b = Vec3::new(inner.x, 0.0, inner.z) - perp;
        let ol_a = Vec3::new(outer.x, 0.0, outer.z) + perp * 0.35;
        let ol_b = Vec3::new(outer.x, 0.0, outer.z) - perp * 0.35;

        let n_top = Vec3::Y;
        mb.add_quad(
            top_inner,
            top_outer,
            ol_a,
            top_outer,
            [0.0, 1.0],
            [1.0, 0.0],
            [1.0, 0.0],
            [1.0, 0.0],
            bark,
            n_top,
        );
        mb.add_quad(
            top_inner,
            bl_a,
            ol_a,
            top_outer,
            [0.0, 1.0],
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            bark,
            -perp.normalize_or_zero(),
        );
        mb.add_quad(
            top_inner,
            top_outer,
            ol_b,
            bl_b,
            [0.0, 1.0],
            [1.0, 1.0],
            [1.0, 0.0],
            [0.0, 0.0],
            bark,
            perp.normalize_or_zero(),
        );
    }
}

// ==================== БЛОБЫ ====================

pub fn displaced_icosphere(
    meshes: &mut Assets<Mesh>,
    radius: f32,
    subdivisions: u32,
    amplitude: f32,
    seed: u32,
) -> Handle<Mesh> {
    let mut mesh = Sphere::new(radius).mesh().ico(subdivisions).unwrap();

    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in positions.iter_mut() {
            let v = Vec3::from(*p);
            let n1 = hash3(v.x, v.y, v.z, seed);
            let n2 = hash3(v.x * 3.0, v.y * 3.0, v.z * 3.0, seed ^ 0x9E37_79B9);
            let s = 1.0 + (n1 - 0.5) * 2.0 * amplitude + (n2 - 0.5) * 2.0 * amplitude * 0.30;
            let nv = (v / radius) * (radius * s);
            *p = [nv.x, nv.y, nv.z];
        }
    }

    recompute_normals(&mut mesh);
    meshes.add(mesh)
}

pub fn rock_blob(
    meshes: &mut Assets<Mesh>,
    radius: f32,
    subdivisions: u32,
    amplitude: f32,
    seed: u32,
) -> Handle<Mesh> {
    let mut mesh = Sphere::new(radius).mesh().ico(subdivisions).unwrap();

    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in positions.iter_mut() {
            let v = Vec3::from(*p);
            let n1 = hash3(v.x, v.y, v.z, seed);
            let n2 = hash3(v.x * 4.0, v.y * 4.0, v.z * 4.0, seed ^ 0x68E3_1A9F);
            let s = 1.0 + (n1 - 0.5) * 2.0 * amplitude + (n2 - 0.5) * 2.0 * amplitude * 0.35;
            let mut ny = (v.y / radius) * radius * s * 0.68;
            if ny < -0.40 * radius {
                ny = -0.40 * radius;
            }
            let nv = Vec3::new((v.x / radius) * radius * s, ny, (v.z / radius) * radius * s);
            *p = [nv.x, nv.y, nv.z];
        }
    }

    recompute_normals(&mut mesh);
    meshes.add(mesh)
}

// ==================== BUSH CLUSTER ====================

pub fn bush_cluster(
    meshes: &mut Assets<Mesh>,
    base_radius: f32,
    subdivisions: u32,
    amplitude: f32,
    seed: u32,
    lobes: u32,
    spread: f32,
    squash_y: f32,
) -> Handle<Mesh> {
    let lobes = lobes.max(2);

    let mut base = Sphere::new(1.0).mesh().ico(subdivisions).unwrap();

    if let Some(VertexAttributeValues::Float32x3(positions)) =
        base.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in positions.iter_mut() {
            let v = Vec3::from(*p);
            let n1 = hash3(v.x, v.y, v.z, seed);
            let n2 = hash3(v.x * 3.0, v.y * 3.0, v.z * 3.0, seed ^ 0x9E37_79B9);
            let s = 1.0 + (n1 - 0.5) * 2.0 * amplitude + (n2 - 0.5) * 2.0 * amplitude * 0.30;
            *p = [v.x * s, v.y * s, v.z * s];
        }
    }
    recompute_normals(&mut base);

    let base_pos: Vec<[f32; 3]> = base
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let base_nrm: Vec<[f32; 3]> = base
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .and_then(|a| a.as_float3())
        .map(|v| v.to_vec())
        .unwrap_or_default();
    let base_idx: Vec<u32> = match base.indices() {
        Some(Indices::U32(v)) => v.clone(),
        Some(Indices::U16(v)) => v.iter().map(|&i| i as u32).collect(),
        None => (0..base_pos.len() as u32).collect(),
    };

    let lobe_count = lobes as usize;
    let vcount = base_pos.len();

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(lobe_count * vcount);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(lobe_count * vcount);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(lobe_count * vcount);
    let mut indices: Vec<u32> = Vec::with_capacity(lobe_count * base_idx.len());

    let mut vertex_offset: u32 = 0;

    for l in 0..lobes {
        let li = l as i32;
        let si = seed as i32;

        let angle = l as f32 / lobes as f32 * std::f32::consts::TAU + hash2(si, li, 0xB0B0) * 1.2;
        let dist = spread * (0.35 + hash2(si, li, 0xB0B1) * 0.65) * base_radius;
        let dx = angle.cos() * dist;
        let dz = angle.sin() * dist;
        let dy = base_radius * (0.15 + hash2(si, li, 0xB0B2) * 0.35);

        let ls = 0.55 + hash2(si, li, 0xB0B3) * 0.45;
        let shade = 0.80 + hash2(si, li, 0xB0B4) * 0.40;

        for p in &base_pos {
            positions.push([
                p[0] * ls * base_radius + dx,
                (p[1] * ls * base_radius) * squash_y + dy,
                p[2] * ls * base_radius + dz,
            ]);
        }
        for n in &base_nrm {
            normals.push(*n);
        }
        for _ in &base_pos {
            colors.push([shade, shade, shade, 1.0]);
        }
        for &i in &base_idx {
            indices.push(i + vertex_offset);
        }
        vertex_offset += vcount as u32;
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    meshes.add(mesh)
}

// ==================== DEBRIS ====================

pub fn fallen_trunk_mesh(
    meshes: &mut Assets<Mesh>,
    radius: f32,
    length: f32,
    seed: u32,
) -> Handle<Mesh> {
    let sides = 10usize;
    let segments = 6usize;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let mut prev_p = Vec3::new(-length * 0.5, 0.0, 0.0);
    let mut prev_r = radius;
    for s in 1..=segments {
        let t = s as f32 / segments as f32;
        let x = -length * 0.5 + length * t;
        let y = ((t * 3.0 + (seed & 0xFF) as f32 * 0.01).sin()) * radius * 0.15;
        let z = ((t * 2.3 + (seed >> 8) as f32 * 0.01).cos()) * radius * 0.10;
        let r = radius * (1.0 - t * 0.15);
        let p = Vec3::new(x, y, z);

        let axis = (p - prev_p).normalize_or_zero();
        let up_ref = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let t1 = axis.cross(up_ref).normalize_or_zero();
        let t2 = axis.cross(t1).normalize_or_zero();

        let base = positions.len() as u32;
        for i in 0..=sides {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            let dir = t1 * a.cos() + t2 * a.sin();

            let pb = prev_p + dir * prev_r;
            let pt = p + dir * r;
            positions.push([pb.x, pb.y, pb.z]);
            positions.push([pt.x, pt.y, pt.z]);
            normals.push([dir.x, dir.y, dir.z]);
            normals.push([dir.x, dir.y, dir.z]);
        }
        for i in 0..sides {
            let b0 = base + (i * 2) as u32;
            let b1 = base + ((i + 1) * 2) as u32;
            let t0 = b0 + 1;
            let t1v = b1 + 1;
            indices.extend_from_slice(&[b0, b1, t0, t0, b1, t1v]);
        }
        prev_p = p;
        prev_r = r;
    }

    meshes.add(finish_mesh(positions, normals, indices))
}

pub fn stump_mesh(meshes: &mut Assets<Mesh>, radius: f32, height: f32, seed: u32) -> Handle<Mesh> {
    let sides = 10usize;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for i in 0..=sides {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let jitter_y = (hash3(dir.x, 0.0, dir.z, seed) - 0.5) * height * 0.25;
        let pb = Vec3::new(dir.x * radius, 0.0, dir.z * radius);
        let pt = Vec3::new(
            dir.x * radius * 0.95,
            height + jitter_y,
            dir.z * radius * 0.95,
        );
        positions.push([pb.x, pb.y, pb.z]);
        positions.push([pt.x, pt.y, pt.z]);
        normals.push([dir.x, 0.0, dir.z]);
        normals.push([dir.x, 0.0, dir.z]);
    }
    for i in 0..sides {
        let b0 = (i * 2) as u32;
        let b1 = ((i + 1) * 2) as u32;
        let t0 = b0 + 1;
        let t1v = b1 + 1;
        indices.extend_from_slice(&[b0, b1, t0, t0, b1, t1v]);
    }
    let cap = positions.len() as u32;
    positions.push([0.0, height + 0.02, 0.0]);
    normals.push([0.0, 1.0, 0.0]);
    for i in 0..sides {
        let t0 = (i * 2 + 1) as u32;
        let t1v = (((i + 1) % sides) * 2 + 1) as u32;
        indices.extend_from_slice(&[cap, t1v, t0]);
    }
    meshes.add(finish_mesh(positions, normals, indices))
}

pub fn root_arc_mesh(
    meshes: &mut Assets<Mesh>,
    length: f32,
    radius: f32,
    seed: u32,
) -> Handle<Mesh> {
    let sides = 6usize;
    let segments = 5usize;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let mut prev_p = Vec3::new(0.0, 0.0, 0.0);
    let mut prev_r = radius;
    for s in 1..=segments {
        let t = s as f32 / segments as f32;
        let x = t * length;
        let y = (t * std::f32::consts::PI * 0.6).sin() * radius * 1.8;
        let r = radius * (1.0 - t * 0.6) + 0.01;
        let p = Vec3::new(x, y.max(0.0), (t + (seed & 0x7) as f32 * 0.02).sin() * 0.05);

        let axis = (p - prev_p).normalize_or_zero();
        let up_ref = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let t1 = axis.cross(up_ref).normalize_or_zero();
        let t2 = axis.cross(t1).normalize_or_zero();

        let base = positions.len() as u32;
        for i in 0..=sides {
            let a = i as f32 / sides as f32 * std::f32::consts::PI + std::f32::consts::PI;
            let dir = t1 * a.cos() + t2 * a.sin();
            let pb = prev_p + dir * prev_r;
            let pt = p + dir * r;
            positions.push([pb.x, pb.y, pb.z]);
            positions.push([pt.x, pt.y, pt.z]);
            normals.push([dir.x, dir.y, dir.z]);
            normals.push([dir.x, dir.y, dir.z]);
        }
        for i in 0..sides {
            let b0 = base + (i * 2) as u32;
            let b1 = base + ((i + 1) * 2) as u32;
            let t0 = b0 + 1;
            let t1v = b1 + 1;
            indices.extend_from_slice(&[b0, b1, t0, t0, b1, t1v]);
        }
        prev_p = p;
        prev_r = r;
    }

    meshes.add(finish_mesh(positions, normals, indices))
}

// ==================== СТВОЛ (legacy) ====================

pub fn tapered_trunk(
    meshes: &mut Assets<Mesh>,
    bottom_radius: f32,
    top_radius: f32,
    height: f32,
    sides: usize,
) -> Handle<Mesh> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for i in 0..sides {
        let a = i as f32 / sides as f32 * std::f32::consts::TAU;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        positions.push([dir.x * bottom_radius, 0.0, dir.z * bottom_radius]);
        positions.push([dir.x * top_radius, height, dir.z * top_radius]);
        let n = Vec3::new(dir.x, 0.15, dir.z).normalize();
        normals.push([n.x, n.y, n.z]);
        normals.push([n.x, n.y, n.z]);
    }
    for i in 0..sides {
        let b = (i * 2) as u32;
        let next = (((i + 1) % sides) * 2) as u32;
        indices.extend_from_slice(&[b, next, b + 1, b + 1, next, next + 1]);
    }
    let cap = positions.len() as u32;
    positions.push([0.0, height, 0.0]);
    normals.push([0.0, 1.0, 0.0]);
    for i in 0..sides {
        let t0 = (i * 2 + 1) as u32;
        let t1 = (((i + 1) % sides) * 2 + 1) as u32;
        indices.extend_from_slice(&[cap, t1, t0]);
    }

    meshes.add(finish_mesh(positions, normals, indices))
}

// ==================== ТРАВА ====================

pub fn grass_blade_mesh(meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
    const SEGMENTS: usize = 4;
    const HEIGHT: f32 = 0.9;
    const HALF_WIDTH: f32 = 0.08;
    const BEND: f32 = 0.26;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for plane in 0..2u32 {
        let rot = Quat::from_rotation_y(plane as f32 * std::f32::consts::FRAC_PI_2);
        let n = rot * Vec3::new(1.0, 0.6, 0.0).normalize();
        let base = positions.len() as u32;
        for s in 0..=SEGMENTS {
            let t = s as f32 / SEGMENTS as f32;
            let w = HALF_WIDTH * (1.0 - 0.8 * t) + 0.008;
            let y = t * HEIGHT;
            let z = BEND * t * t;
            let a = rot * Vec3::new(-w, y, z);
            let b = rot * Vec3::new(w, y, z);
            positions.push([a.x, a.y, a.z]);
            positions.push([b.x, b.y, b.z]);
            normals.push([n.x, n.y, n.z]);
            normals.push([n.x, n.y, n.z]);
        }
        for s in 0..SEGMENTS {
            let r0 = base + (s * 2) as u32;
            let r1 = base + ((s + 1) * 2) as u32;
            indices.extend_from_slice(&[r0, r1, r0 + 1, r0 + 1, r1, r1 + 1]);
        }
    }
    meshes.add(finish_mesh(positions, normals, indices))
}

pub fn reed_blade_mesh(meshes: &mut Assets<Mesh>, height: f32) -> Handle<Mesh> {
    const SEGMENTS: usize = 3;
    const HALF_WIDTH: f32 = 0.035;
    const BEND: f32 = 0.08;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for plane in 0..2u32 {
        let rot = Quat::from_rotation_y(plane as f32 * std::f32::consts::FRAC_PI_2);
        let n = rot * Vec3::new(1.0, 0.3, 0.0).normalize();
        let base = positions.len() as u32;
        for s in 0..=SEGMENTS {
            let t = s as f32 / SEGMENTS as f32;
            let w = HALF_WIDTH * (1.0 - 0.7 * t) + 0.004;
            let y = t * height;
            let z = BEND * t * t;
            let a = rot * Vec3::new(-w, y, z);
            let b = rot * Vec3::new(w, y, z);
            positions.push([a.x, a.y, a.z]);
            positions.push([b.x, b.y, b.z]);
            normals.push([n.x, n.y, n.z]);
            normals.push([n.x, n.y, n.z]);
        }
        for s in 0..SEGMENTS {
            let r0 = base + (s * 2) as u32;
            let r1 = base + ((s + 1) * 2) as u32;
            indices.extend_from_slice(&[r0, r1, r0 + 1, r0 + 1, r1, r1 + 1]);
        }
    }
    meshes.add(finish_mesh(positions, normals, indices))
}

// ==================== ЛИСТЬЯ ====================

#[allow(clippy::too_many_arguments)]
fn push_leaf(
    positions: &mut Vec<[f32; 3]>,
    normals: &mut Vec<[f32; 3]>,
    indices: &mut Vec<u32>,
    length: f32,
    width: f32,
    lift: f32,
    droop: f32,
    segments: usize,
    rot: Quat,
) {
    let base = positions.len() as u32;
    let n = rot * Vec3::new(0.25, 1.0, 0.0).normalize();
    for s in 0..=segments {
        let t = s as f32 / segments as f32;
        let w = width * (1.0 - t) + 0.02;
        let x = t * length;
        let y = lift * t - droop * t * t;
        let a = rot * Vec3::new(x, y, -w);
        let b = rot * Vec3::new(x, y, w);
        positions.push([a.x, a.y, a.z]);
        positions.push([b.x, b.y, b.z]);
        normals.push([n.x, n.y, n.z]);
        normals.push([n.x, n.y, n.z]);
    }
    for s in 0..segments {
        let r0 = base + (s * 2) as u32;
        let r1 = base + ((s + 1) * 2) as u32;
        indices.extend_from_slice(&[r0, r1, r0 + 1, r0 + 1, r1, r1 + 1]);
    }
}

pub fn palm_leaf_mesh(meshes: &mut Assets<Mesh>, length: f32, width: f32) -> Handle<Mesh> {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    push_leaf(
        &mut positions,
        &mut normals,
        &mut indices,
        length,
        width,
        0.45,
        1.3,
        8,
        Quat::IDENTITY,
    );
    meshes.add(finish_mesh(positions, normals, indices))
}

pub fn fern_frond_mesh(meshes: &mut Assets<Mesh>, length: f32) -> Handle<Mesh> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let leaflets = 6;
    let nn = Vec3::new(0.2, 0.9, 0.0).normalize();

    for i in 0..leaflets {
        let t = (i as f32 + 1.0) / (leaflets as f32 + 1.0);
        let y = t * length;
        let bend = 0.18 * t * t;
        let leaf_len = (1.0 - t * 0.5) * length * 0.32;
        for side in [-1.0f32, 1.0] {
            let root = Vec3::new(0.0, y, bend);
            let tip = Vec3::new(side * leaf_len, y + leaf_len * 0.25, bend + leaf_len * 0.4);
            let mid = Vec3::new(side * leaf_len * 0.4, y + 0.02, bend + leaf_len * 0.15);
            let base = positions.len() as u32;
            positions.push([root.x, root.y, root.z]);
            positions.push([mid.x, mid.y, mid.z]);
            positions.push([tip.x, tip.y, tip.z]);
            normals.push([nn.x, nn.y, nn.z]);
            normals.push([nn.x, nn.y, nn.z]);
            normals.push([nn.x, nn.y, nn.z]);
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }
    meshes.add(finish_mesh(positions, normals, indices))
}

// ==================== ЦВЕТОК ====================

pub fn flower_mesh(meshes: &mut Assets<Mesh>, radius: f32) -> Handle<Mesh> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let petals = 5;
    for i in 0..petals {
        let a = i as f32 / petals as f32 * std::f32::consts::TAU;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-dir.z, 0.0, dir.x) * radius * 0.35;
        let base = positions.len() as u32;
        let tip = dir * radius + Vec3::Y * radius * 0.15;
        let p0 = Vec3::Y * 0.02 - side;
        let p1 = Vec3::Y * 0.02 + side;
        positions.push([p0.x, p0.y, p0.z]);
        positions.push([p1.x, p1.y, p1.z]);
        positions.push([tip.x, tip.y, tip.z]);
        let n = [0.0, 1.0, 0.0];
        normals.push(n);
        normals.push(n);
        normals.push(n);
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    }
    let base = positions.len() as u32;
    let stem_w = radius * 0.06;
    positions.push([-stem_w, 0.0, 0.0]);
    positions.push([stem_w, 0.0, 0.0]);
    positions.push([0.0, radius * 0.6, 0.0]);
    let n = [0.0, 0.3, 1.0];
    normals.push(n);
    normals.push(n);
    normals.push(n);
    indices.extend_from_slice(&[base, base + 1, base + 2]);

    meshes.add(finish_mesh(positions, normals, indices))
}

// ==================== КРИСТАЛЛ ====================

pub fn crystal_shard_mesh(
    meshes: &mut Assets<Mesh>,
    radius: f32,
    height: f32,
    sides: usize,
) -> Handle<Mesh> {
    let sides = sides.max(3);
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let apex = Vec3::new(0.0, height, 0.0);
    let ring: Vec<Vec3> = (0..sides)
        .map(|i| {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            Vec3::new(a.cos() * radius, 0.0, a.sin() * radius)
        })
        .collect();

    for i in 0..sides {
        let a = ring[i];
        let b = ring[(i + 1) % sides];
        let normal = (b - a).cross(apex - a).normalize_or_zero();
        let base = positions.len() as u32;
        positions.push([a.x, a.y, a.z]);
        positions.push([b.x, b.y, b.z]);
        positions.push([apex.x, apex.y, apex.z]);
        normals.push([normal.x, normal.y, normal.z]);
        normals.push([normal.x, normal.y, normal.z]);
        normals.push([normal.x, normal.y, normal.z]);
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    let cbase = positions.len() as u32;
    positions.push([0.0, 0.0, 0.0]);
    normals.push([0.0, -1.0, 0.0]);
    for r in &ring {
        positions.push([r.x, r.y, r.z]);
        normals.push([0.0, -1.0, 0.0]);
    }
    for i in 0..sides {
        let a = cbase + 1 + i as u32;
        let b = cbase + 1 + ((i + 1) % sides) as u32;
        indices.extend_from_slice(&[cbase, b, a]);
    }

    let mut mesh = finish_mesh(positions, normals, indices);
    recompute_normals(&mut mesh);
    meshes.add(mesh)
}

// ==================== ФАУНА ====================

pub fn streamlined_body(
    meshes: &mut Assets<Mesh>,
    length: f32,
    radius: f32,
    seed: u32,
) -> Handle<Mesh> {
    let mut mesh = Sphere::new(radius).mesh().ico(2).unwrap();

    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        let stretch = length / radius.max(0.001);
        for p in positions.iter_mut() {
            let v = Vec3::from(*p);
            let z = v.z * stretch * 0.5;
            let taper = if z < 0.0 {
                1.0 - (-z / (length * 0.5)).clamp(0.0, 1.0) * 0.65
            } else {
                1.0 - (z / (length * 0.5)).clamp(0.0, 1.0) * 0.30
            };
            let n = hash3(v.x, v.y, v.z, seed);
            let bump = 1.0 + (n - 0.5) * 0.08;
            *p = [v.x * taper * bump, v.y * taper * bump, z];
        }
    }

    recompute_normals(&mut mesh);
    meshes.add(mesh)
}

pub fn fin_mesh(meshes: &mut Assets<Mesh>, length: f32, height: f32) -> Handle<Mesh> {
    let positions = vec![
        [0.0, 0.0, 0.0],
        [-length, 0.0, -length * 0.3],
        [0.0, height, -length * 0.15],
    ];
    let n = [0.0f32, 0.0, 1.0];
    let normals = vec![n, n, n];
    let indices = vec![0u32, 1, 2, 0, 2, 1];
    meshes.add(finish_mesh(positions, normals, indices))
}
