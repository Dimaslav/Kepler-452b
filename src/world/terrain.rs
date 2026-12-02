//! Terrain: FBM elevation + климат.
//!
//! Обновления:
//!   * континент — 3 октавы (было 1) для изрезанной береговой линии;
//!   * горы — ridged-noise хребты (не "размазка");
//!   * предгорья между холмами и горами;
//!   * эрозия (сглаживание) + микрорельеф;
//!   * диапазон высот расширен.

use noise::{NoiseFn, Perlin};

use super::world_map::split_seed;

pub struct TerrainSource {
    continent_a: Perlin,
    continent_b: Perlin,
    continent_c: Perlin,
    belt: Perlin,
    ridge_a: Perlin,
    ridge_b: Perlin,
    hills_a: Perlin,
    hills_b: Perlin,
    detail: Perlin,
    warp_x: Perlin,
    warp_z: Perlin,
    moisture: Perlin,
    hardness: Perlin,
}

impl TerrainSource {
    pub fn from_seed(seed: u64) -> Self {
        Self {
            continent_a: Perlin::new(split_seed(seed, 1)),
            continent_b: Perlin::new(split_seed(seed, 2)),
            continent_c: Perlin::new(split_seed(seed, 3)),
            belt: Perlin::new(split_seed(seed, 4)),
            ridge_a: Perlin::new(split_seed(seed, 5)),
            ridge_b: Perlin::new(split_seed(seed, 6)),
            hills_a: Perlin::new(split_seed(seed, 7)),
            hills_b: Perlin::new(split_seed(seed, 8)),
            detail: Perlin::new(split_seed(seed, 9)),
            warp_x: Perlin::new(split_seed(seed, 10)),
            warp_z: Perlin::new(split_seed(seed, 11)),
            moisture: Perlin::new(split_seed(seed, 12)),
            hardness: Perlin::new(split_seed(seed, 13)),
        }
    }

    /// Сырая высота (без сглаживания).
    fn elevation_raw(&self, x: f32, z: f32) -> f32 {
        let wx = self
            .warp_x
            .get([(x * 0.00008) as f64, (z * 0.00008) as f64]) as f32
            * 400.0;
        let wz = self
            .warp_z
            .get([(x * 0.00008) as f64, (z * 0.00008) as f64]) as f32
            * 400.0;
        let qx = (x + wx) as f64;
        let qz = (z + wz) as f64;

        // ---- Континент: 3 октавы (было 1) ----
        let c1 = self.continent_a.get([qx * 0.000012, qz * 0.000012]) as f32;
        let c2 = self.continent_b.get([qx * 0.00005, qz * 0.00005]) as f32;
        let c3 = self.continent_c.get([qx * 0.0002, qz * 0.0002]) as f32;
        let c = c1 * 0.55 + c2 * 0.30 + c3 * 0.15;
        let c_shift = c + 0.15;
        let land = ss(-0.08, 0.25, c_shift);

        let base = if c_shift < 0.0 {
            c_shift * 800.0 // океан до -800
        } else {
            c_shift * 400.0 // суша до +400
        };

        // ---- Горы: ridged-noise хребты ----
        let b = self.belt.get([qx * 0.000045, qz * 0.000045]) as f32 * 0.5 + 0.5;
        let belt_mask = ss(0.30, 0.70, b);

        let r1 = ridge(self.ridge_a.get([qx * 0.00009, qz * 0.00009]) as f32);
        let r2 = ridge(self.ridge_b.get([qx * 0.00024, qz * 0.00024]) as f32);
        let peaks = r1 * (0.6 + 0.4 * r2);
        let mountains = peaks * belt_mask * land * 1150.0;

        // ---- Предгорья (плавный переход от холмов к горам) ----
        let h1 = self.hills_a.get([qx * 0.0006, qz * 0.0006]) as f32;
        let h2 = self.hills_b.get([qx * 0.0018, qz * 0.0018]) as f32;
        let h3 = self.hills_a.get([qx * 0.0050, qz * 0.0050]) as f32;
        let hfbm = h1 * 0.55 + h2 * 0.30 + h3 * 0.15;

        let foothills = hfbm * (150.0 + 120.0 * belt_mask) * land * (1.0 - belt_mask * 0.5);

        // ---- Холмы ----
        let hills = hfbm * (75.0 + 40.0 * belt_mask) * land;

        // ---- Деталь (микрорельеф) ----
        let d1 = self.detail.get([qx * 0.008, qz * 0.008]) as f32;
        let d2 = self.detail.get([qx * 0.030, qz * 0.030]) as f32;
        let d3 = self.detail.get([qx * 0.080, qz * 0.080]) as f32;
        let detail = d1 * 8.0 + d2 * 4.0 + d3 * 2.0;

        base + mountains + foothills + hills + detail
    }

    /// Публичная высота с эрозией (сглаживание).
    pub fn elevation(&self, x: f32, z: f32) -> f32 {
        let e = self.elevation_raw(x, z);

        // Простое сглаживание (усреднение с соседями)
        let e1 = self.elevation_raw(x + 12.0, z);
        let e2 = self.elevation_raw(x - 12.0, z);
        let e3 = self.elevation_raw(x, z + 12.0);
        let e4 = self.elevation_raw(x, z - 12.0);
        let e5 = self.elevation_raw(x + 8.0, z + 8.0);
        let e6 = self.elevation_raw(x - 8.0, z - 8.0);

        (e * 0.4 + (e1 + e2 + e3 + e4) * 0.1 + (e5 + e6) * 0.05) / 0.9
    }

    pub fn moisture(&self, x: f32, z: f32) -> f32 {
        let m1 = self
            .moisture
            .get([(x * 0.00004) as f64, (z * 0.00004) as f64]) as f32
            * 0.5
            + 0.5;
        let m2 = self
            .moisture
            .get([(x * 0.00015) as f64, (z * 0.00015) as f64]) as f32
            * 0.5
            + 0.5;
        (m1 * 0.65 + m2 * 0.35).clamp(0.05, 1.0)
    }

    pub fn hardness(&self, x: f32, z: f32) -> f32 {
        self.hardness
            .get([(x * 0.00005) as f64, (z * 0.00005) as f64]) as f32
            * 0.5
            + 0.5
    }

    pub fn temperature(&self, z: f32, elevation: f32, season_offset: f32) -> f32 {
        let lat = (z * 0.000015).sin();
        let base = 32.0 - lat.abs() * 34.0;
        base - elevation.max(0.0) * 0.006 + season_offset
    }
}

#[inline]
fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn ridge(v: f32) -> f32 {
    (1.0 - v.abs()).clamp(0.0, 1.0).powi(2)
}
