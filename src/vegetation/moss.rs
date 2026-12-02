//! Мерж травиного ковра: множество blades в один mesh.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::Indices;

pub(super) struct MossBlade {
    pub pos: Vec3,
    pub yaw: f32,
    pub tilt: f32,
    pub height: f32,
    pub color: [f32; 4],
}

pub(super) fn build_moss_mesh(base: &Mesh, blades: &[MossBlade], local_center: Vec3) -> Mesh {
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

    let vcount = base_pos.len();
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(blades.len() * vcount);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(blades.len() * base_nrm.len());
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(blades.len() * vcount);
    let mut indices: Vec<u32> = Vec::with_capacity(blades.len() * base_idx.len());

    let mut vertex_offset: u32 = 0;
    for b in blades {
        let rot = Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.tilt);
        for p in &base_pos {
            let v = rot * Vec3::new(p[0], p[1] * b.height, p[2]) + b.pos;
            let local = v - local_center;
            positions.push([local.x, local.y, local.z]);
        }
        for n in &base_nrm {
            let rn = rot * Vec3::from(*n);
            normals.push([rn.x, rn.y, rn.z]);
        }
        for p in &base_pos {
            let t = (p[1] / 0.9).clamp(0.0, 1.0);
            let shade = 0.4 + 0.6 * t;
            colors.push([
                b.color[0] * shade,
                b.color[1] * shade,
                b.color[2] * shade,
                1.0,
            ]);
        }
        for &i in &base_idx {
            indices.push(i + vertex_offset);
        }
        vertex_offset += vcount as u32;
    }

    let mut mesh = Mesh::new(base.primitive_topology(), RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}
