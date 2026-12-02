use bevy::prelude::*;
use super::CHUNK_SIZE;
pub const CANOPY_RES: usize = 24;
pub struct CanopyField {
    origin: Vec2,
    cell: f32,
    shadow: Vec<f32>,
    edge: Vec<f32>,
}

impl CanopyField {
    pub fn new(origin: Vec2) -> Self {
        let n = CANOPY_RES * CANOPY_RES;
        Self {
            origin,
            cell: CHUNK_SIZE / CANOPY_RES as f32,
            shadow: vec![0.0; n],
            edge: vec![0.0; n],
        }
    }

    /// Добавить мягкий диск тени радиуса `radius` в точке `pos`.
    pub fn deposit(&mut self, pos: Vec2, radius: f32, strength: f32) {
        if radius <= 0.0 || strength <= 0.0 {
            return;
        }

        let r_cells = radius / self.cell;
        let cx = (pos.x - self.origin.x) / self.cell - 0.5;
        let cz = (pos.y - self.origin.y) / self.cell - 0.5;

        let i0 = ((cx - r_cells).floor() as i32).max(0);
        let i1 = ((cx + r_cells).ceil() as i32).min(CANOPY_RES as i32 - 1);
        let j0 = ((cz - r_cells).floor() as i32).max(0);
        let j1 = ((cz + r_cells).ceil() as i32).min(CANOPY_RES as i32 - 1);

        for j in j0..=j1 {
            for i in i0..=i1 {
                let dx = i as f32 - cx;
                let dz = j as f32 - cz;
                let d = (dx * dx + dz * dz).sqrt();
                if d > r_cells {
                    continue;
                }
                let t = 1.0 - d / r_cells;
                let w = t * t * (3.0 - 2.0 * t);
                let idx = j as usize * CANOPY_RES + i as usize;
                self.shadow[idx] = (self.shadow[idx] + w * strength).min(1.0);
            }
        }
    }

    /// После всех deposits вычислить edge map.
    pub fn finish(&mut self) {
        for idx in 0..self.shadow.len() {
            let s = self.shadow[idx];
            // Парабола: peak=1 при s=0.5, =0 при s=0 или s=1.
            self.edge[idx] = (4.0 * s * (1.0 - s)).max(0.0);
        }
    }

    /// Bilinear sample shadow и edge.
    pub fn sample(&self, x: f32, z: f32) -> (f32, f32) {
        let fx = (x - self.origin.x) / self.cell - 0.5;
        let fz = (z - self.origin.y) / self.cell - 0.5;
        let i0 = fx.floor() as i32;
        let j0 = fz.floor() as i32;
        let tx = fx - i0 as f32;
        let tz = fz - j0 as f32;

        let n = CANOPY_RES as i32;
        let get = |arr: &[f32], i: i32, j: i32| -> f32 {
            let ii = i.clamp(0, n - 1) as usize;
            let jj = j.clamp(0, n - 1) as usize;
            arr[jj * CANOPY_RES + ii]
        };

        let s00 = get(&self.shadow, i0, j0);
        let s10 = get(&self.shadow, i0 + 1, j0);
        let s01 = get(&self.shadow, i0, j0 + 1);
        let s11 = get(&self.shadow, i0 + 1, j0 + 1);
        let sh = (s00 * (1.0 - tx) + s10 * tx) * (1.0 - tz) + (s01 * (1.0 - tx) + s11 * tx) * tz;

        let e00 = get(&self.edge, i0, j0);
        let e10 = get(&self.edge, i0 + 1, j0);
        let e01 = get(&self.edge, i0, j0 + 1);
        let e11 = get(&self.edge, i0 + 1, j0 + 1);
        let ed = (e00 * (1.0 - tx) + e10 * tx) * (1.0 - tz) + (e01 * (1.0 - tx) + e11 * tx) * tz;

        (sh, ed)
    }
}
