//! Общий рендер карты: ОДИН цветовой код для minimap.

use crate::discovery::DISCOVERY_CELL;
use crate::world::{Biome, Sample, WaterKind};

pub const UNEXPLORED_COLOR: [u8; 4] = [7, 10, 17, 255];

#[inline]
pub fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

pub fn map_color(s: &Sample) -> [u8; 4] {
    // === DEBUG: подсветка типов воды для отладки гидрологии. ===
    // Убрать после того, как реки будут визуально проверены.
    match s.water_kind {
        WaterKind::Ocean => return [12, 40, 140, 255],
        WaterKind::River => return [30, 200, 255, 255], // ярко-голубой
        WaterKind::Lake => return [160, 40, 200, 255],  // фиолетовый
        WaterKind::None => {}
    }

    if s.elevation < 2.2 && s.water_kind == WaterKind::None {
        return [214, 198, 150, 255];
    }

    if s.temperature < -4.0 {
        return [235, 240, 248, 255];
    }

    if s.elevation > 380.0 {
        let t = ((s.elevation - 380.0) / 300.0).clamp(0.0, 1.0);
        return [
            lerp_u8(125, 150, t),
            lerp_u8(118, 148, t),
            lerp_u8(110, 152, t),
            255,
        ];
    }

    let base: [u8; 3] = match s.biome {
        Biome::Desert => [196, 168, 110],
        Biome::Savanna => [176, 162, 92],
        Biome::Field => [158, 160, 84],
        Biome::Grassland => [120, 152, 78],
        Biome::Forest => [62, 104, 56],
        Biome::Rainforest => [40, 92, 48],
        Biome::Taiga => [72, 98, 74],
        Biome::Tundra => [142, 142, 122],
        Biome::Canyon => [176, 108, 66],
        Biome::Mountain => [128, 120, 112],
        Biome::Swamp => [70, 78, 48],
        Biome::Ocean | Biome::Beach | Biome::River | Biome::Lake => [150, 160, 130],
        Biome::SnowPeaks => [235, 240, 248],
    };

    let shade = ((s.elevation / 300.0).clamp(0.0, 1.0) - 0.5) * 0.25;
    let f = 1.0 + shade;
    [
        ((base[0] as f32 * f).round().clamp(0.0, 255.0)) as u8,
        ((base[1] as f32 * f).round().clamp(0.0, 255.0)) as u8,
        ((base[2] as f32 * f).round().clamp(0.0, 255.0)) as u8,
        255,
    ]
}

#[inline]
pub fn discovery_cell_of(wx: f32, wz: f32) -> bevy::math::IVec2 {
    bevy::math::IVec2::new(
        (wx / DISCOVERY_CELL).floor() as i32,
        (wz / DISCOVERY_CELL).floor() as i32,
    )
}
