use bevy::prelude::*;
use std::sync::Arc;
use super::biome::{self, Biome};
use super::hydro::HydroField;
use super::terrain::TerrainSource;

// ==================== КОНСТАНТЫ ====================

pub const SEA_LEVEL: f32 = 0.0;
pub const WORLD_WATER_EPS: f32 = 0.05;
pub const WORLDGEN_VERSION: u32 = 13;

/// Ширина сглаживания между карвингом и сырым рельефом.
const BANK_BLEND_W: f32 = 10.0;
/// Ширина долины реки (множитель от ширины русла).
const VALLEY_WIDTH_MULT: f32 = 8.0;
/// Минимальная ширина долины.
const VALLEY_MIN_WIDTH: f32 = 50.0;

// ==================== SEED ====================

#[derive(Resource, Clone, Copy, Debug)]
pub struct WorldSeed(pub u64);

impl Default for WorldSeed {
    fn default() -> Self {
        Self(0x1234_5678_9ABC_DEF0)
    }
}

pub fn split_seed(seed: u64, stream: u64) -> u32 {
    let mut x = seed.wrapping_add(stream.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x ^ (x >> 32)) as u32
}

// ==================== WaterKind ====================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterKind {
    None,
    Ocean,
    River,
    Lake,
}

// ==================== Sample ====================

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub elevation: f32,
    pub temperature: f32,
    pub moisture: f32,
    pub flow: f32,
    pub flow_dir: Vec2,
    pub floodplain: f32,
    pub lake: f32,
    pub field: f32,
    pub water_level: f32,
    pub water_depth: f32,
    pub water_kind: WaterKind,
    pub biome: Biome,
    pub river_channel: f32,
    pub river_bank: f32,
    pub river_inner_bank: f32,
    pub river_outer_bank: f32,
    pub rock_hardness: f32,
}

impl Sample {
    #[inline]
    pub fn has_water(&self) -> bool {
        self.water_depth > WORLD_WATER_EPS
    }
}

// ==================== WorldMap ====================

#[derive(Resource, Clone)]
pub struct WorldMap {
    pub seed: u64,
    pub terrain: Arc<TerrainSource>,
    pub hydro: Arc<HydroField>,
    pub season_temp_offset: f32,
}

impl Default for WorldMap {
    fn default() -> Self {
        Self::from_seed(0x1234_5678_9ABC_DEF0)
    }
}

impl WorldMap {
    pub fn from_seed(seed: u64) -> Self {
        let terrain = Arc::new(TerrainSource::from_seed(seed));
        let hydro = Arc::new(HydroField::from_seed(seed));

        Self {
            seed,
            terrain,
            hydro,
            season_temp_offset: 0.0,
        }
    }

    pub fn smooth_elevation(&self, x: f32, z: f32) -> f32 {
        self.terrain.elevation(x, z)
    }

    pub fn sample(&self, x: f32, z: f32) -> Sample {
        let raw_e = self.terrain.elevation(x, z);
        let hardness = self.terrain.hardness(x, z);

        let h = self.hydro.lookup(x, z);

        let (
            elevation,
            water_level,
            water_depth,
            water_kind,
            flow,
            flow_dir,
            channel,
            floodplain,
            inner,
            outer,
        ) = if h.is_none() {
            (
                raw_e,
                f32::NEG_INFINITY,
                0.0f32,
                WaterKind::None,
                0.0,
                Vec2::ZERO,
                0.0,
                0.0,
                0.0,
                0.0,
            )
        } else {
            let d = h.distance;
            let hw = h.half_width;
            let bank_w = (2.5 + hw * 0.9).max(3.5);
            let profile_elev;

            if h.water_kind == 2 {
                // Озеро
                let w = h.channel.clamp(0.0, 1.0);
                profile_elev = raw_e * (1.0 - w) + h.bed * w;
            } else {
                // Река
                let depth = (h.surface - h.bed).max(0.2);
                if d <= hw {
                    let t = d / hw;
                    profile_elev = h.bed + depth * t * t;
                } else if d <= hw + bank_w {
                    let t = (d - hw) / bank_w;
                    let t_ease = t * t * (3.0 - 2.0 * t);
                    profile_elev = h.surface + (raw_e - h.surface) * t_ease;
                } else {
                    profile_elev = raw_e;
                }
            }

            // Вес карвинга (русло + берега)
            let weight = if d <= hw + bank_w {
                1.0
            } else if d < hw + bank_w + BANK_BLEND_W {
                let t = (d - hw - bank_w) / BANK_BLEND_W;
                let s = 1.0 - t;
                s * s * (3.0 - 2.0 * s)
            } else {
                0.0
            };

            let mut elev = raw_e * (1.0 - weight) + profile_elev * weight;

            // ---- Долина реки (широкое сглаживание) ----
            if h.water_kind == 1 {
                let valley_width = (hw * VALLEY_WIDTH_MULT + VALLEY_MIN_WIDTH).max(50.0);
                if d < valley_width {
                    let t = (d / valley_width).clamp(0.0, 1.0);
                    let valley_weight = 1.0 - t * t * (3.0 - 2.0 * t);
                    // Плавно опускаем рельеф к уровню реки
                    let valley_target = h.surface + 2.0; // чуть выше уровня воды
                    elev = elev * (1.0 - valley_weight * 0.4) + valley_target * valley_weight * 0.4;
                }
            }

            let wet = h.water && h.surface > elev + WORLD_WATER_EPS;
            let kind = if !wet {
                WaterKind::None
            } else if h.water_kind == 2 {
                WaterKind::Lake
            } else {
                WaterKind::River
            };

            let wl = if wet { h.surface } else { f32::NEG_INFINITY };
            let wd = if wet {
                (h.surface - elev).max(0.0)
            } else {
                0.0
            };

            let flow_v = (h.flow_speed / 3.0).clamp(0.0, 1.0) * h.channel;

            (
                elev,
                wl,
                wd,
                kind,
                flow_v,
                h.flow_dir,
                h.channel,
                h.floodplain,
                h.inner_bank,
                h.outer_bank,
            )
        };

        // ---- Ocean baseline ----
        let (water_level, water_depth, water_kind) = if elevation < SEA_LEVEL {
            (
                SEA_LEVEL,
                (SEA_LEVEL - elevation).max(0.0),
                WaterKind::Ocean,
            )
        } else {
            (water_level, water_depth, water_kind)
        };

        // ---- Климат ----
        let temperature = self
            .terrain
            .temperature(z, elevation, self.season_temp_offset);

        let precip = self.terrain.moisture(x, z);

        let bank = (floodplain - channel).max(0.0);
        let ocean_moist = if elevation < SEA_LEVEL { 0.15 } else { 0.0 };

        let moisture = (precip + flow * 0.20 + floodplain * 0.18 + ocean_moist).clamp(0.0, 1.0);

        // Уклон нужен только там, где по высоте и температуре возможно поле.
        let field = if elevation > SEA_LEVEL + 5.0
            && elevation < SEA_LEVEL + 120.0
            && temperature > 4.0
            && temperature < 27.0
        {
            let e1 = self.terrain.elevation(x + 8.0, z);
            let e2 = self.terrain.elevation(x - 8.0, z);
            let e3 = self.terrain.elevation(x, z + 8.0);
            let e4 = self.terrain.elevation(x, z - 8.0);

            let dx = (e1 - e2) / 16.0;
            let dz = (e3 - e4) / 16.0;
            let slope = (dx * dx + dz * dz).sqrt();

            if slope < 0.08 {
                let elev_factor =
                    (1.0 - (elevation - SEA_LEVEL - 5.0) / 115.0).clamp(0.0, 1.0);
                let slope_factor = (1.0 - slope / 0.08).clamp(0.0, 1.0);
                let temp_factor = ((temperature - 4.0) / 23.0).clamp(0.0, 1.0);

                (elev_factor * 0.5 + slope_factor * 0.3 + temp_factor * 0.2)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            }
        } else {
            0.0
        };

        let lake = if matches!(water_kind, WaterKind::Lake | WaterKind::Ocean) {
            1.0
        } else {
            0.0
        };

        Sample {
            elevation,
            temperature,
            moisture,
            flow,
            flow_dir,
            floodplain,
            lake,
            field,
            water_level,
            water_depth,
            water_kind,
            biome: match water_kind {
                WaterKind::Ocean => Biome::Ocean,
                WaterKind::River => Biome::River,
                WaterKind::Lake => Biome::Lake,
                WaterKind::None => biome::classify(
                    elevation,
                    SEA_LEVEL,
                    temperature,
                    moisture,
                    flow,
                    lake,
                    field,
                ),
            },
            river_channel: channel,
            river_bank: bank,
            river_inner_bank: inner,
            river_outer_bank: outer,
            rock_hardness: hardness,
        }
    }

    /// Ищет сухое и достаточно ровное место.
    /// Предпочитает саванну и луга, но сохраняет запасной вариант.
    pub fn find_spawn(&self) -> Vec3 {
        const STEP: f32 = 24.0;
        const MAX_RING: i32 = 400;
        const PREFERRED_SEARCH_RINGS: i32 = 100;

        let mut fallback: Option<Vec3> = None;

        for ring in 0..=MAX_RING {
            for i in -ring..=ring {
                for j in -ring..=ring {
                    if i.abs() != ring && j.abs() != ring {
                        continue;
                    }

                    let x = i as f32 * STEP;
                    let z = j as f32 * STEP;
                    let e = self.terrain.elevation(x, z);

                    if !(30.0..500.0).contains(&e) {
                        continue;
                    }

                    let hx = self.terrain.elevation(x + 4.0, z);
                    let hz = self.terrain.elevation(x, z + 4.0);
                    let slope = ((hx - e).powi(2) + (hz - e).powi(2)).sqrt() / 4.0;

                    if slope > 0.35 {
                        continue;
                    }

                    let s = self.sample(x, z);

                    if s.has_water() {
                        continue;
                    }

                    // Используем итоговую высоту с учётом гидрологии.
                    let position = Vec3::new(x, s.elevation, z);

                    if matches!(s.biome, Biome::Savanna | Biome::Grassland) {
                        return position;
                    }

                    if fallback.is_none() {
                        fallback = Some(position);
                    }
                }
            }

            // Если подходящий биом не найден поблизости,
            // не заставляем игрока ждать полного поиска.
            if ring >= PREFERRED_SEARCH_RINGS {
                if let Some(position) = fallback {
                    return position;
                }
            }
        }

        warn!("find_spawn: подходящей суши не найдено, ищу самую высокую точку");

        let mut best = (0.0f32, 0.0f32, f32::NEG_INFINITY);

        for i in 0..256 {
            let a = i as f32 * std::f32::consts::TAU / 256.0;

            for r in [2000.0f32, 4000.0, 6000.0] {
                let x = a.cos() * r;
                let z = a.sin() * r;
                let e = self.terrain.elevation(x, z);

                if e > best.2 {
                    best = (x, z, e);
                }
            }
        }

        Vec3::new(best.0, best.2.max(2.0), best.1)
    }
}
