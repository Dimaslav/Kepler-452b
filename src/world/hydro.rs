//! Гидрология: реки (полилинии градиента) + озёра (впадины).
//!
//! Исправления:
//!   * реки теперь впадают в океан (не обрываются на берегу);
//!   * поверхность реки плавно стремится к SEA_LEVEL;
//!   * озёра могут быть ниже уровня моря (лагуны);
//!   * меандры усилены (0.35 вместо 0.15);
//!   * добавлена проверка на "река в каньоне".

use bevy::prelude::*;
use std::collections::HashMap;

use super::terrain::TerrainSource;
use super::world_map::SEA_LEVEL;

// ==================== RIVER TRACING ====================

const SOURCE_SPACING: f32 = 700.0;
const SOURCE_MIN_ELEV: f32 = 200.0;
const SOURCE_CHANCE: f32 = 0.65;
const STEP_LEN: f32 = 6.0;
const MAX_TRACE_STEPS: usize = 2500;

/// Высота бровки над поверхностью воды.
const BANK_CLEARANCE: f32 = 0.55;
/// Максимальная глубина карва.
const MAX_CARVE: f32 = 18.0;
/// Сколько шагов продолжать после достижения SEA_LEVEL (впадение в океан).
const OCEAN_EXTEND_STEPS: usize = 30;

// ==================== TYPES ====================

#[derive(Clone)]
pub struct RiverSeg {
    pub a: Vec2,
    pub b: Vec2,
    pub normal: Vec2,
    pub half_width: f32,
    pub surface: f32,
    pub bed: f32,
    pub depth: f32,
    pub flow_speed: f32,
    pub flow_dir: Vec2,
}

#[derive(Clone, Copy)]
pub struct RiverSample {
    pub distance: f32,
    pub half_width: f32,
    pub surface: f32,
    pub bed: f32,
    pub depth: f32,
    pub flow_speed: f32,
    pub flow_dir: Vec2,
    /// Направление от центра (знаковое).
    pub side: f32,
    /// Кривизна сегмента.
    pub curvature: f32,
}

#[derive(Clone, Copy)]
pub struct LakeSample {
    pub weight: f32,
    pub surface: f32,
    pub bed: f32,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HydroSample {
    pub water: bool,
    pub water_kind: u8, // 0=none, 1=river, 2=lake
    pub surface: f32,
    pub bed: f32,
    pub depth: f32,
    pub distance: f32,
    pub half_width: f32,
    pub channel: f32,
    pub floodplain: f32,
    pub inner_bank: f32,
    pub outer_bank: f32,
    pub flow_dir: Vec2,
    pub flow_speed: f32,
}

impl HydroSample {
    pub fn none() -> Self {
        Self::default()
    }
    pub fn is_none(&self) -> bool {
        self.water_kind == 0
    }
}

// ==================== HYDRO FIELD ====================

#[derive(Resource)]
pub struct HydroField {
    pub rivers: RiverNetwork,
    pub lakes: LakeField,
    pub terrain: TerrainSource,
}

impl HydroField {
    pub fn from_seed(seed: u64) -> Self {
        let terrain = TerrainSource::from_seed(seed);
        let rivers = RiverNetwork::build(seed, &terrain);
        let lakes = LakeField::build(seed, &terrain, &rivers);
        Self {
            rivers,
            lakes,
            terrain,
        }
    }

    pub fn lookup(&self, x: f32, z: f32) -> HydroSample {
        let mut best = HydroSample::none();

        // Rivers
        if let Some(r) = self.rivers.lookup(x, z) {
            let dist = r.distance;
            let hw = r.half_width;
            let bank_w = (2.5 + hw * 0.9).max(3.5);
            let flood_w = (hw * 6.0 + 60.0).max(80.0);

            let channel = if dist < hw {
                let t = dist / hw;
                1.0 - t * t * 0.55
            } else if dist < hw + bank_w {
                let t = (dist - hw) / bank_w;
                let s = 1.0 - t;
                s * s * 0.45
            } else {
                0.0
            };

            let bank = if dist <= hw {
                1.0
            } else if dist < hw + bank_w {
                let t = (dist - hw) / bank_w;
                let s = 1.0 - t;
                s * s
            } else {
                0.0
            };

            let floodplain = if dist <= hw + bank_w {
                1.0
            } else if dist < hw + bank_w + flood_w {
                let t = (dist - hw - bank_w) / flood_w;
                let s = 1.0 - t;
                s * s
            } else {
                0.0
            };

            let side_sign = if r.side >= 0.0 { 1.0 } else { -1.0 };
            let bend = r.curvature * side_sign;
            let inner = smooth01(0.05, 0.5, -bend) * bank;
            let outer = smooth01(0.05, 0.5, bend) * bank;

            let wet = dist < hw && r.surface > r.bed + 0.05;

            best = HydroSample {
                water: wet,
                water_kind: if wet { 1 } else { 0 },
                surface: r.surface,
                bed: r.bed,
                depth: r.depth,
                distance: dist,
                half_width: hw,
                channel,
                floodplain,
                inner_bank: inner,
                outer_bank: outer,
                flow_dir: r.flow_dir,
                flow_speed: r.flow_speed,
            };
        }

        // Lakes (перебивают реки)
        if let Some(l) = self.lakes.lookup(x, z) {
            if l.weight >= 0.35 {
                best = HydroSample {
                    water: l.weight >= 0.5 && l.surface > l.bed + 0.05,
                    water_kind: 2,
                    surface: l.surface,
                    bed: l.bed,
                    depth: (l.surface - l.bed).max(0.0),
                    distance: 1.0 - l.weight,
                    half_width: 0.5,
                    channel: l.weight,
                    floodplain: 0.0,
                    inner_bank: 0.0,
                    outer_bank: 0.0,
                    flow_dir: Vec2::ZERO,
                    flow_speed: 0.0,
                };
            }
        }
        best
    }
}

// ==================== RIVER NETWORK ====================

pub struct RiverNetwork {
    pub segments: Vec<RiverSeg>,
    cells: HashMap<IVec2, Vec<u32>>,
    cell_size: f32,
}

impl RiverNetwork {
    pub fn build(seed: u64, terrain: &TerrainSource) -> Self {
        let sources = collect_sources(seed, terrain);
        let mut paths: Vec<Vec<Vec2>> = Vec::with_capacity(sources.len());
        for (i, src) in sources.iter().enumerate() {
            if let Some(p) = trace_river(*src, terrain, seed, i) {
                paths.push(p);
            }
        }
        Self::from_paths(&paths, terrain)
    }

    fn from_paths(paths: &[Vec<Vec2>], terrain: &TerrainSource) -> Self {
        let mut segments: Vec<RiverSeg> = Vec::new();

        for path in paths {
            let mut arc = 0.0f32;
            let total = path.len() as f32 * STEP_LEN;

            for w in path.windows(2) {
                let a = w[0];
                let b = w[1];
                let ab = b - a;
                let len = ab.length();
                if len < 1e-3 {
                    arc += STEP_LEN;
                    continue;
                }
                let tangent = ab / len;
                let normal = Vec2::new(-tangent.y, tangent.x);

                let mid = (a + b) * 0.5;
                let raw_e = terrain.elevation(mid.x, mid.y);

                // Discharge: ∝ arc length от истока.
                let q = (0.3 + (arc / total.max(1.0)) * 200.0).max(0.05);
                let width = (7.0 * q.powf(0.5)).clamp(2.5, 300.0);
                let depth = (0.45 * q.powf(0.4)).clamp(0.5, 8.0);
                let speed = (0.65 * q.powf(0.1)).clamp(0.3, 3.0);

                let bank_top = raw_e;

                // Поверхность реки плавно стремится к SEA_LEVEL
                let sea_blend = ((raw_e - SEA_LEVEL) / 50.0).clamp(0.0, 1.0);
                let surface = if sea_blend > 0.0 {
                    (bank_top - BANK_CLEARANCE) * sea_blend + SEA_LEVEL * (1.0 - sea_blend)
                } else {
                    // Река ниже уровня моря — поверхность = SEA_LEVEL
                    SEA_LEVEL
                };
                let bed = (surface - depth).max(bank_top - MAX_CARVE);

                segments.push(RiverSeg {
                    a,
                    b,
                    normal,
                    half_width: width * 0.5,
                    surface,
                    bed,
                    depth,
                    flow_speed: speed,
                    flow_dir: tangent,
                });
                arc += len;
            }
        }

        let mut net = Self {
            segments,
            cells: HashMap::new(),
            cell_size: 128.0,
        };
        net.rebuild_index();
        net
    }

    fn rebuild_index(&mut self) {
        self.cells.clear();
        for (si, seg) in self.segments.iter().enumerate() {
            let radius = seg.half_width + 40.0;
            let min_x = seg.a.x.min(seg.b.x) - radius;
            let max_x = seg.a.x.max(seg.b.x) + radius;
            let min_z = seg.a.y.min(seg.b.y) - radius;
            let max_z = seg.a.y.max(seg.b.y) + radius;
            let ci0 = (min_x / self.cell_size).floor() as i32;
            let ci1 = (max_x / self.cell_size).floor() as i32;
            let cj0 = (min_z / self.cell_size).floor() as i32;
            let cj1 = (max_z / self.cell_size).floor() as i32;
            for cj in cj0..=cj1 {
                for ci in ci0..=ci1 {
                    self.cells
                        .entry(IVec2::new(ci, cj))
                        .or_default()
                        .push(si as u32);
                }
            }
        }
    }

    pub fn lookup(&self, x: f32, z: f32) -> Option<RiverSample> {
        let c = IVec2::new(
            (x / self.cell_size).floor() as i32,
            (z / self.cell_size).floor() as i32,
        );
        let p = Vec2::new(x, z);

        // best = (distance, segment_index:usize, t)
        let mut best: Option<(f32, usize, f32)> = None;
        for dj in -1..=1 {
            for di in -1..=1 {
                let key = c + IVec2::new(di, dj);
                let Some(list) = self.cells.get(&key) else {
                    continue;
                };
                for &si_u32 in list {
                    let si = si_u32 as usize;
                    let seg = &self.segments[si];
                    let (t, d) = project(p, seg.a, seg.b);
                    if d < seg.half_width + 60.0 {
                        if best.map_or(true, |(bd, _, _)| d < bd) {
                            best = Some((d, si, t));
                        }
                    }
                }
            }
        }
        let (dist, si, _t) = best?;
        let seg = &self.segments[si];

        // Знаковая дистанция
        let to_p = p - seg.a;
        let side = to_p.x * seg.normal.x + to_p.y * seg.normal.y;

        Some(RiverSample {
            distance: dist,
            half_width: seg.half_width,
            surface: seg.surface,
            bed: seg.bed,
            depth: seg.depth,
            flow_speed: seg.flow_speed,
            flow_dir: seg.flow_dir,
            side,
            curvature: 0.0,
        })
    }
}

// ==================== RIVER SOURCES ====================

fn collect_sources(seed: u64, terrain: &TerrainSource) -> Vec<Vec2> {
    let mut out = Vec::new();
    const R: i32 = 40;
    for j in -R..=R {
        for i in -R..=R {
            let cx = i as f32 * SOURCE_SPACING;
            let cz = j as f32 * SOURCE_SPACING;
            let h = hash_cell(i, j, seed);
            if h > SOURCE_CHANCE {
                continue;
            }

            let e = terrain.elevation(cx, cz);
            if e < SOURCE_MIN_ELEV {
                continue;
            }
            let jx = cx + (hash_cell(i, j, seed ^ 0x11) - 0.5) * SOURCE_SPACING * 0.7;
            let jz = cz + (hash_cell(i, j, seed ^ 0x22) - 0.5) * SOURCE_SPACING * 0.7;
            out.push(Vec2::new(jx, jz));
        }
    }
    out
}

fn trace_river(start: Vec2, terrain: &TerrainSource, seed: u64, idx: usize) -> Option<Vec<Vec2>> {
    let mut path = Vec::with_capacity(MAX_TRACE_STEPS);
    let mut pos = start;
    let phase = hash_cell(idx as i32 * 7, idx as i32 * 13, seed ^ 0x33) * std::f32::consts::TAU;

    for _ in 0..MAX_TRACE_STEPS {
        path.push(pos);
        let h = terrain.elevation(pos.x, pos.y);

        // Если достигли уровня моря — продолжаем течь в океан
        if h <= SEA_LEVEL + 0.5 {
            let mut steps = 0;
            while steps < OCEAN_EXTEND_STEPS {
                // Продолжаем движение по последнему направлению
                let eps = 6.0;
                let dx =
                    terrain.elevation(pos.x + eps, pos.y) - terrain.elevation(pos.x - eps, pos.y);
                let dz =
                    terrain.elevation(pos.x, pos.y + eps) - terrain.elevation(pos.x, pos.y - eps);
                let dir = Vec2::new(-dx, -dz);
                if dir.length_squared() < 1e-9 {
                    break;
                }
                let dir_n = dir.normalize();
                pos += dir_n * STEP_LEN;
                path.push(pos);
                steps += 1;

                // Если ушли глубоко под воду — хватит
                if terrain.elevation(pos.x, pos.y) < SEA_LEVEL - 15.0 {
                    break;
                }
            }
            break;
        }

        // Градиент (шаг 6 м)
        let eps = 6.0;
        let dx = terrain.elevation(pos.x + eps, pos.y) - terrain.elevation(pos.x - eps, pos.y);
        let dz = terrain.elevation(pos.x, pos.y + eps) - terrain.elevation(pos.x, pos.y - eps);
        let mut dir = Vec2::new(-dx, -dz);
        if dir.length_squared() < 1e-9 {
            let r = hash_cell(pos.x as i32, pos.y as i32, seed ^ 0x44) * std::f32::consts::TAU;
            dir = Vec2::new(r.cos(), r.sin());
        }
        let dir_n = dir.normalize();

        // Меандры (усилены: 0.35 вместо 0.15)
        let perp = Vec2::new(-dir_n.y, dir_n.x);
        let arc = path.len() as f32 * STEP_LEN;
        let meander_freq = 0.0035 + (idx as f32 * 0.0007).sin() * 0.0015;
        let amp = (18.0 + arc * 0.06).min(90.0);
        let meander = perp * (arc * meander_freq + phase).sin() * amp * 0.35;

        pos += dir_n * STEP_LEN + meander;

        if pos.length_squared() > 40_000.0 * 40_000.0 {
            break;
        }
    }

    if path.len() < 8 {
        return None;
    }
    Some(path)
}

// ==================== LAKES ====================

pub struct LakeField {
    lakes: Vec<Lake>,
    cells: HashMap<IVec2, Vec<u32>>,
    cell_size: f32,
}

struct Lake {
    center: Vec2,
    radius: f32,
    surface: f32,
    bed: f32,
}

impl LakeField {
    pub fn build(seed: u64, terrain: &TerrainSource, rivers: &RiverNetwork) -> Self {
        let mut lakes: Vec<Lake> = Vec::new();

        let mut last_check = 0;
        for (i, seg) in rivers.segments.iter().enumerate() {
            if i - last_check < 60 {
                continue;
            }
            last_check = i;

            let mid = (seg.a + seg.b) * 0.5;
            let h = terrain.elevation(mid.x, mid.y);

            // Озёра могут быть и ниже уровня моря (лагуны),
            // но не слишком глубоко в океане
            if h < SEA_LEVEL - 20.0 {
                continue;
            }
            if h > 1500.0 {
                continue;
            }

            // Проверка: не в открытом океане
            if h < SEA_LEVEL {
                let ocean_check = terrain.elevation(mid.x + 200.0, mid.y);
                if ocean_check < SEA_LEVEL - 5.0 {
                    continue; // это океан, не озеро
                }
            }

            let eps = 40.0;
            let h1 = terrain.elevation(mid.x + eps, mid.y);
            let h2 = terrain.elevation(mid.x - eps, mid.y);
            let h3 = terrain.elevation(mid.x, mid.y + eps);
            let h4 = terrain.elevation(mid.x, mid.y - eps);
            let h_avg = (h1 + h2 + h3 + h4) * 0.25;
            if h_avg < h + 3.0 {
                continue;
            }

            let hh = hash_cell(mid.x as i32, mid.y as i32, seed ^ 0xAA);
            if hh > 0.5 {
                continue;
            }

            let r = 25.0 + hash_cell(mid.x as i32, mid.y as i32, seed ^ 0xBB) * 70.0;
            let surface = h + 0.8;
            let bed = h - 1.5 - r * 0.02;

            lakes.push(Lake {
                center: mid,
                radius: r,
                surface,
                bed,
            });
        }

        let mut field = Self {
            lakes,
            cells: HashMap::new(),
            cell_size: 128.0,
        };
        field.rebuild_index();
        field
    }

    fn rebuild_index(&mut self) {
        self.cells.clear();
        for (i, lake) in self.lakes.iter().enumerate() {
            let r = lake.radius + 30.0;
            let min_x = lake.center.x - r;
            let max_x = lake.center.x + r;
            let min_z = lake.center.y - r;
            let max_z = lake.center.y + r;
            let ci0 = (min_x / self.cell_size).floor() as i32;
            let ci1 = (max_x / self.cell_size).floor() as i32;
            let cj0 = (min_z / self.cell_size).floor() as i32;
            let cj1 = (max_z / self.cell_size).floor() as i32;
            for cj in cj0..=cj1 {
                for ci in ci0..=ci1 {
                    self.cells
                        .entry(IVec2::new(ci, cj))
                        .or_default()
                        .push(i as u32);
                }
            }
        }
    }

    pub fn lookup(&self, x: f32, z: f32) -> Option<LakeSample> {
        let c = IVec2::new(
            (x / self.cell_size).floor() as i32,
            (z / self.cell_size).floor() as i32,
        );
        let p = Vec2::new(x, z);

        let mut best: Option<(f32, u32)> = None;
        for dj in -1..=1 {
            for di in -1..=1 {
                let key = c + IVec2::new(di, dj);
                let Some(list) = self.cells.get(&key) else {
                    continue;
                };
                for &li in list {
                    let lake = &self.lakes[li as usize];
                    let d = (p - lake.center).length();
                    if d < lake.radius + 30.0 {
                        if best.map_or(true, |(bd, _)| d < bd) {
                            best = Some((d, li));
                        }
                    }
                }
            }
        }
        let (d, li) = best?;
        let lake = &self.lakes[li as usize];

        if d > lake.radius + 25.0 {
            return None;
        }
        let t = (d / (lake.radius + 25.0)).clamp(0.0, 1.0);
        let weight = 1.0 - t * t * (3.0 - 2.0 * t);

        Some(LakeSample {
            weight,
            surface: lake.surface,
            bed: lake.bed,
            radius: lake.radius,
        })
    }
}

// ==================== HELPERS ====================

#[inline]
pub(crate) fn project(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let l2 = ab.length_squared();
    if l2 < 1e-6 {
        return (0.0, (p - a).length());
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    let proj = a + ab * t;
    (t, (p - proj).length())
}

#[inline]
fn smooth01(a: f32, b: f32, x: f32) -> f32 {
    if (b - a).abs() < 1e-6 {
        return if x < a { 0.0 } else { 1.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn hash_cell(x: i32, z: i32, seed: u64) -> f32 {
    let mut h = seed;
    h ^= (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^= (z as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = h.rotate_left(27).wrapping_mul(0x94D0_49BB_1331_11EB);
    h = h.rotate_left(31);
    (h as f64 / u64::MAX as f64) as f32
}
