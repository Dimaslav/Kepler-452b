//! Локальные параметры участка: уклон, влажность, grove, веса видов.

use bevy::prelude::*;
use noise::NoiseFn;

use crate::util::{bell, smoothstep};
use crate::world::{Biome, WorldMap};

use super::species::TreeSpecies;
use super::{CHUNK_SIZE, ForestNoise};

#[inline]
pub(super) fn world_to_chunk(x: f32, z: f32) -> IVec2 {
    IVec2::new(
        (x / CHUNK_SIZE).floor() as i32,
        (z / CHUNK_SIZE).floor() as i32,
    )
}

pub(super) fn slope_at(map: &WorldMap, x: f32, z: f32) -> f32 {
    let d = 2.0;
    let h = map.sample(x, z).elevation;
    let hx = map.sample(x + d, z).elevation - h;
    let hz = map.sample(x, z + d).elevation - h;
    let hn = map.sample(x - d, z).elevation - h;
    let hw = map.sample(x, z - d).elevation - h;
    ((hx - hn).powi(2) + (hz - hw).powi(2)).sqrt() / (2.0 * d)
}

pub(super) fn dry_land_clearance(map: &WorldMap, x: f32, z: f32, clearance: f32) -> bool {
    if map.sample(x, z).has_water() {
        return false;
    }
    const DIRS: [(f32, f32); 8] = [
        (1.0, 0.0),
        (-1.0, 0.0),
        (0.0, 1.0),
        (0.0, -1.0),
        (0.7071, 0.7071),
        (-0.7071, 0.7071),
        (0.7071, -0.7071),
        (-0.7071, -0.7071),
    ];
    for (dx, dz) in DIRS {
        if map
            .sample(x + dx * clearance, z + dz * clearance)
            .has_water()
        {
            return false;
        }
    }
    true
}

pub(super) fn moisture_forest(moisture: f32, temp: f32) -> f32 {
    let wet = ((moisture - 0.30) / 0.45).clamp(0.0, 1.0);
    let t = 1.0 - ((temp - 13.0) / 18.0).abs().min(1.0).powi(2);
    (wet * (0.25 + 0.75 * t)).clamp(0.0, 1.0)
}

pub(super) fn savanna_tree_factor(moisture: f32, temp: f32) -> f32 {
    let warmth = smoothstep(5.0, 18.0, temp);
    let moisture = moisture.clamp(0.0, 1.0);

    let dry_limit = 0.35 + moisture * 0.65;
    let wet_limit = 1.0 - smoothstep(0.72, 0.95, moisture) * 0.25;

    (warmth * dry_limit * wet_limit).clamp(0.0, 1.0)
}

pub(super) fn grove_value(noise: &ForestNoise, x: f32, z: f32, freq: f64) -> f32 {
    let macro_forest = noise.perlin.get([x as f64 * freq, z as f64 * freq]);
    let patches = noise.perlin.get([x as f64 * 0.002, z as f64 * 0.002]);
    ((macro_forest * 0.75 + patches * 0.25) * 0.5 + 0.5).clamp(0.0, 1.0) as f32
}

#[inline]
fn tree_climate(t: f32) -> f32 {
    smoothstep(-8.0, 2.0, t) * (1.0 - smoothstep(27.0, 38.0, t))
}

#[inline]
pub(super) fn biome_factor(b: Biome) -> f32 {
    match b {
        Biome::Forest => 1.00,
        Biome::Rainforest => 1.20,
        Biome::Taiga => 0.85,
        Biome::Grassland => 0.72,
        Biome::Field => 0.58,
        Biome::Savanna => 0.62,
        Biome::Tundra => 0.12,
        Biome::Mountain => 0.10,
        Biome::Swamp => 0.15,
        Biome::Canyon => 0.10,
        _ => 0.0,
    }
}

pub(super) fn species_weights(
    t: f32,
    m: f32,
    e: f32,
    slope: f32,
    flow: f32,
    blend: f32,
) -> [f32; 7] {
    let tl = tree_climate(t);
    let mut w = [
        bell(t, 15.0, 11.0) * bell(m, 0.52, 0.40) * (1.0 - smoothstep(700.0, 1300.0, e)) * tl,
        bell(t, 6.0, 13.0)
            * bell(m, 0.50, 0.50)
            * (1.0 - smoothstep(0.65, 1.0, slope))
            * (0.7 + 0.3 * smoothstep(500.0, 1400.0, e))
            * tl,
        bell(t, 11.0, 9.0) * bell(m, 0.48, 0.45) * (1.0 - smoothstep(900.0, 1600.0, e)) * tl,
        smoothstep(0.25, 0.5, flow)
            * bell(t, 19.0, 8.0)
            * smoothstep(0.50, 0.65, m)
            * (1.0 - smoothstep(600.0, 1200.0, e))
            * tl,
        (smoothstep(4.0, -3.0, t) + smoothstep(1200.0, 2200.0, e)).clamp(0.0, 1.0) * 0.35,
        (bell(t, 17.0, 10.0).max(0.25))
            * smoothstep(0.60, 0.75, m)
            * (1.0 - smoothstep(500.0, 1100.0, e))
            * tl,
        smoothstep(800.0, 1700.0, e)
            * (1.0 - smoothstep(0.45, 0.65, m))
            * (bell(slope, 0.35, 0.30).max(0.15)),
    ];
    let p = blend.max(0.1);
    for v in w.iter_mut() {
        *v = v.powf(1.0 / p);
    }
    let sum: f32 = w.iter().sum();
    if sum <= 0.0 {
        if t < 6.0 {
            w[1] = 1.0;
        } else if m > 0.65 {
            w[5] = 1.0;
        } else {
            w[0] = 1.0;
        }
    } else {
        for v in w.iter_mut() {
            *v /= sum;
        }
    }
    w
}

pub(super) fn pick_species_weighted(
    t: f32,
    m: f32,
    e: f32,
    slope: f32,
    flow: f32,
    blend: f32,
    roll: f32,
) -> TreeSpecies {
    let w = species_weights(t, m, e, slope, flow, blend);
    let mut acc = 0.0;
    for (i, wi) in w.iter().enumerate() {
        acc += wi;
        if roll < acc {
            return match i {
                0 => TreeSpecies::Quercus,
                1 => TreeSpecies::Pinus,
                2 => TreeSpecies::Betula,
                3 => TreeSpecies::Palmus,
                4 => TreeSpecies::Lithodendron,
                5 => TreeSpecies::Fungodendron,
                _ => TreeSpecies::Crystallophytum,
            };
        }
    }
    TreeSpecies::Quercus
}
