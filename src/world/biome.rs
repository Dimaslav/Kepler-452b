//! Биомы: осадки (moisture) × температура.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Biome {
    Ocean,
    Beach,
    River,
    Lake,
    Field,
    Desert,
    Savanna,
    Grassland,
    Forest,
    Rainforest,
    Taiga,
    Tundra,
    Mountain,
    SnowPeaks,
    Canyon,
    Swamp,
}

impl Biome {
    pub fn name(&self) -> &'static str {
        match self {
            Biome::Ocean => "Океан",
            Biome::Beach => "Пляж",
            Biome::River => "Река",
            Biome::Lake => "Озеро",
            Biome::Field => "Поля",
            Biome::Desert => "Пустыня",
            Biome::Savanna => "Саванна",
            Biome::Grassland => "Луга",
            Biome::Forest => "Лес",
            Biome::Rainforest => "Джунгли",
            Biome::Taiga => "Тайга",
            Biome::Tundra => "Тундра",
            Biome::Mountain => "Горы",
            Biome::SnowPeaks => "Снежные пики",
            Biome::Canyon => "Каньоны",
            Biome::Swamp => "Болота",
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn classify(
    elevation: f32,
    sea_level: f32,
    temp: f32,
    moisture: f32,
    _flow: f32,
    _lake: f32,
    field: f32,
) -> Biome {
    if elevation < sea_level + 4.0 {
        return Biome::Beach;
    }
    if field > 0.65 && (4.0..24.0).contains(&temp) && moisture > 0.45 {
        return Biome::Field;
    }
    if elevation > 600.0 && temp < -3.0 {
        return Biome::SnowPeaks;
    }
    if elevation > 450.0 {
        return Biome::Mountain;
    }
    if moisture < 0.12 && elevation > 60.0 && temp > 8.0 {
        return Biome::Canyon;
    }
    if moisture > 0.85 && elevation < sea_level + 12.0 && temp > 2.0 {
        return Biome::Swamp;
    }
    if temp < -5.0 {
        return Biome::Tundra;
    }
    if temp < 5.0 {
        return if moisture > 0.35 {
            Biome::Taiga
        } else {
            Biome::Tundra
        };
    }
    if temp < 20.0 {
        if moisture > 0.65 {
            return Biome::Forest;
        }
        if moisture > 0.30 {
            return Biome::Grassland;
        }
        return Biome::Savanna;
    }
    if moisture > 0.78 {
        return Biome::Rainforest;
    }
    if moisture > 0.18 {
        return Biome::Savanna;
    }
    Biome::Desert
}
