pub mod sun {
    use bevy::prelude::*;
    pub const HIGH: Vec3 = Vec3::new(1.00, 0.93, 0.78);
    pub const LOW: Vec3 = Vec3::new(1.00, 0.72, 0.43);
    pub const HORIZON: Vec3 = Vec3::new(1.00, 0.54, 0.31);
    pub const LUX_NOON: f32 = 105_000.0;
    pub const LOW_TOP: f32 = 0.38;
}

pub mod moon {
    use bevy::prelude::*;
    pub const COLOR: Vec3 = Vec3::new(0.60, 0.64, 0.88);
    pub const LUX_MAX: f32 = 90.0;
    pub const MIN_ALT: f32 = -0.05;
}

// ==================== НЕБО ====================

pub mod sky {
    use bevy::prelude::*;
    pub const ZENITH_DAY: Vec3 = Vec3::new(0.24, 0.34, 0.42);
    pub const HORIZON_DAY: Vec3 = Vec3::new(0.72, 0.68, 0.56);
    pub const BELOW_DAY: Vec3 = Vec3::new(0.47, 0.43, 0.35);
    pub const ZENITH_NIGHT: Vec3 = Vec3::new(0.006, 0.012, 0.032);
    pub const HORIZON_NIGHT: Vec3 = Vec3::new(0.018, 0.026, 0.052);
    pub const BELOW_NIGHT: Vec3 = Vec3::new(0.004, 0.006, 0.016);
    pub const SUN_GLOW: Vec3 = Vec3::new(1.00, 0.66, 0.34);
    pub const ANTI_GLOW: Vec3 = Vec3::new(0.49, 0.43, 0.48);
    pub const TWILIGHT_BAND: Vec3 = Vec3::new(0.79, 0.43, 0.36);
}

// ==================== ОКРУЖАЮЩИЙ СВЕТ ====================

pub mod ambient {
    use bevy::prelude::*;
    pub const DAY: Vec3 = Vec3::new(0.72, 0.70, 0.66);
    pub const SUNSET: Vec3 = Vec3::new(0.52, 0.40, 0.44);
    pub const NIGHT: Vec3 = Vec3::new(0.028, 0.036, 0.070);
    pub const BRIGHTNESS_DAY: f32 = 28_000.0;
    pub const BRIGHTNESS_NIGHT: f32 = 900.0;
}

// ==================== ТУМАН ====================

pub mod fog {
    use bevy::prelude::*;
    pub const DAY: Vec3 = Vec3::new(0.73, 0.68, 0.56);
    pub const SUNSET: Vec3 = Vec3::new(0.95, 0.63, 0.39);
    pub const NIGHT: Vec3 = Vec3::new(0.020, 0.028, 0.052);
    pub const BASE_DENSITY: f32 = 1.0 / 4500.0;
    pub const LOW_ALT_BOOST: f32 = 0.40;
    pub const LOW_ALT_RANGE: f32 = 25.0;
}

// ==================== ВОДА ====================

pub mod water {
    pub const SHALLOW_RIVER: (f32, f32, f32) = (0.10, 0.32, 0.38);
    pub const SHALLOW_LAKE: (f32, f32, f32) = (0.12, 0.34, 0.28);
    pub const SHALLOW_OCEAN: (f32, f32, f32) = (0.08, 0.28, 0.40);
    pub const DEEP: (f32, f32, f32) = (0.010, 0.070, 0.110);

    pub const VIS_SURFACE: f32 = 42.0;
    pub const VIS_DEEP: f32 = 16.0;

    /// Река — светло-бирюзовый, alpha ~0.72.
    pub const SURFACE_RIVER: (f32, f32, f32, f32) = (0.20, 0.52, 0.58, 0.72);
    /// Озеро — насыщенный бирюзово-зелёный.
    pub const SURFACE_LAKE: (f32, f32, f32, f32) = (0.16, 0.46, 0.44, 0.78);
    /// Океан — стально-синий.
    pub const SURFACE_OCEAN: (f32, f32, f32, f32) = (0.10, 0.30, 0.48, 0.85);
}

// ==================== ЭКСПОЗИЦИЯ ====================

pub mod exposure {
    pub const EV_DAY: f32 = 12.0;
    pub const EV_NIGHT: f32 = 8.5;
    pub const EV_INITIAL: f32 = 12.0;
    pub const ADAPT_SPEED: f32 = 1.5;
    pub const UW_BOOST: f32 = 0.9;
}

// ==================== ПОСТ-ОБРАБОТКА ====================

pub mod postfx {
    pub const BLOOM_INTENSITY: f32 = 0.11;
    pub const BLOOM_LOW_FREQ_BOOST: f32 = 0.55;
    pub const BLOOM_LOW_FREQ_CURVATURE: f32 = 0.85;
    pub const BLOOM_HIGH_PASS: f32 = 1.0;
    pub const VIGNETTE_INTENSITY: f32 = 0.10;
    pub const VIGNETTE_RADIUS: f32 = 1.20;
    pub const VIGNETTE_SMOOTHNESS: f32 = 0.60;
}

// ==================== РАСТИТЕЛЬНОСТЬ ====================

pub mod vegetation {
    use bevy::prelude::*;
    pub const LEAVES_MAIN: Vec3 = Vec3::new(0.24, 0.34, 0.10);
    pub const LEAVES_LIGHT: Vec3 = Vec3::new(0.36, 0.46, 0.14);
    pub const LEAVES_WARM: Vec3 = Vec3::new(0.38, 0.36, 0.10);
    pub const LEAVES_DARK: Vec3 = Vec3::new(0.12, 0.18, 0.06);
    pub const LEAVES_COLD: Vec3 = Vec3::new(0.20, 0.30, 0.14);
    pub const BARK: Vec3 = Vec3::new(0.72, 0.60, 0.46);
    pub const BARK_LITHO: Vec3 = Vec3::new(0.80, 0.72, 0.62);
    pub const BARK_FAR: Vec3 = Vec3::new(0.58, 0.48, 0.38);
    pub const BARK_TRUNK_BASE: Vec3 = Vec3::new(0.42, 0.32, 0.24);
    pub const BARK_TRUNK_TOP: Vec3 = Vec3::new(0.66, 0.54, 0.42);
    pub const BARK_ROOT: Vec3 = Vec3::new(0.36, 0.27, 0.21);
    pub const BRANCH_BASE: Vec3 = Vec3::new(0.48, 0.36, 0.26);
    pub const BRANCH_TIP: Vec3 = Vec3::new(0.62, 0.48, 0.34);
    pub const BRANCH_SUB_BASE: Vec3 = Vec3::new(0.44, 0.32, 0.24);
    pub const BRANCH_SUB_TIP: Vec3 = Vec3::new(0.56, 0.42, 0.30);
    pub const CUSHION: Vec3 = Vec3::new(0.26, 0.38, 0.14);
    pub const SUCCULENT: Vec3 = Vec3::new(0.42, 0.46, 0.24);
    pub const GLOWBUSH: Vec3 = Vec3::new(0.46, 0.22, 0.10);
    pub const MOSS_BLADE: Vec3 = Vec3::new(0.32, 0.42, 0.18);
    pub const ROSETTE: Vec3 = Vec3::new(0.34, 0.42, 0.20);
    pub const FERN: Vec3 = Vec3::new(0.22, 0.36, 0.12);
    pub const CHEM_STEM: Vec3 = Vec3::new(0.46, 0.38, 0.30);
    pub const CHEM_CAP: Vec3 = Vec3::new(0.40, 0.30, 0.24);
    pub const LUMI_STEM: Vec3 = Vec3::new(0.60, 0.52, 0.42);
    pub const LUMI_CAP: Vec3 = Vec3::new(0.68, 0.42, 0.18);
    pub const DEADWOOD: Vec3 = Vec3::new(0.42, 0.34, 0.26);
    pub const ROCK: Vec3 = Vec3::new(0.60, 0.56, 0.50);
    pub const FAR_FOLIAGE: Vec3 = Vec3::new(0.20, 0.26, 0.10);
    pub const FAR_FOLIAGE_COLD: Vec3 = Vec3::new(0.16, 0.22, 0.12);
    pub const MOSS_DRY_A: [f32; 4] = [0.38, 0.32, 0.10, 1.0];
    pub const MOSS_DRY_B: [f32; 4] = [0.54, 0.46, 0.14, 1.0];
    pub const MOSS_COLD_A: [f32; 4] = [0.22, 0.18, 0.28, 1.0];
    pub const MOSS_COLD_B: [f32; 4] = [0.28, 0.22, 0.34, 1.0];
    pub const MOSS_WET_A: [f32; 4] = [0.10, 0.18, 0.08, 1.0];
    pub const MOSS_WET_B: [f32; 4] = [0.14, 0.24, 0.12, 1.0];
    pub const MOSS_ARID_A: [f32; 4] = [0.10, 0.08, 0.10, 1.0];
    pub const MOSS_ARID_B: [f32; 4] = [0.14, 0.10, 0.10, 1.0];
    pub const MOSS_TEMP_A: [f32; 4] = [0.12, 0.10, 0.14, 1.0];
    pub const MOSS_TEMP_B: [f32; 4] = [0.18, 0.13, 0.17, 1.0];
}

// ==================== ТЕРРЕЙН ====================

pub mod terrain {
    use bevy::prelude::*;

    pub const FOREST: Vec3 = Vec3::new(0.56, 0.66, 0.36);
    pub const RAINFOREST: Vec3 = Vec3::new(0.48, 0.66, 0.34);
    pub const TAIGA: Vec3 = Vec3::new(0.56, 0.62, 0.44);
    pub const GRASSLAND: Vec3 = Vec3::new(0.66, 0.70, 0.36);
    pub const FIELD: Vec3 = Vec3::new(0.76, 0.68, 0.38);
    pub const SAVANNA: Vec3 = Vec3::new(0.84, 0.70, 0.40);
    pub const DESERT: Vec3 = Vec3::new(0.92, 0.78, 0.52);
    pub const CANYON: Vec3 = Vec3::new(0.78, 0.54, 0.36);
    pub const SWAMP: Vec3 = Vec3::new(0.46, 0.52, 0.34);
    pub const TUNDRA: Vec3 = Vec3::new(0.66, 0.64, 0.56);
    pub const MOUNTAIN: Vec3 = Vec3::new(0.66, 0.60, 0.52);
    pub const SNOW_PEAKS: Vec3 = Vec3::new(0.98, 0.96, 0.92);
    pub const BEACH: Vec3 = Vec3::new(0.90, 0.78, 0.56);
    pub const WATERBED: Vec3 = Vec3::new(0.56, 0.60, 0.56);

    pub const ROCK: Vec3 = Vec3::new(0.62, 0.56, 0.48);
    pub const SNOW: Vec3 = Vec3::new(0.99, 0.97, 0.92);
    pub const CANYON_DARK: Vec3 = Vec3::new(0.64, 0.40, 0.26);
    pub const CANYON_LIGHT: Vec3 = Vec3::new(0.90, 0.66, 0.44);

    pub const RIVER_BED: Vec3 = Vec3::new(0.46, 0.44, 0.36);
    pub const RIVER_GRAVEL: Vec3 = Vec3::new(0.62, 0.56, 0.46);
    pub const RIVER_EROSION: Vec3 = Vec3::new(0.62, 0.48, 0.36);
    pub const RIVER_EROSION_HARD: Vec3 = Vec3::new(0.52, 0.44, 0.40);
    pub const RIVER_SAND: Vec3 = Vec3::new(0.92, 0.82, 0.62);
    pub const RIVER_BANK_WET: Vec3 = Vec3::new(0.44, 0.40, 0.34);
    pub const LAKE_BED: Vec3 = Vec3::new(0.38, 0.46, 0.40);
    pub const OCEAN_ABYSS: Vec3 = Vec3::new(0.24, 0.32, 0.38);

    pub const WARM_TINT: Vec3 = Vec3::new(1.08, 1.00, 0.88);
    pub const COLD_TINT: Vec3 = Vec3::new(0.94, 0.98, 1.06);
}

// ==================== ФАУНА ====================

pub mod creature {
    use bevy::prelude::*;
    pub const ARMA_SKIN: Vec3 = Vec3::new(0.20, 0.15, 0.10);
    pub const ARMA_ARMOR: Vec3 = Vec3::new(0.40, 0.34, 0.26);
    pub const ARMA_EYE: Vec3 = Vec3::new(1.00, 0.72, 0.28);
    pub const ARMA_EYE_EMISSIVE: (f32, f32, f32, f32) = (0.50, 0.28, 0.06, 1.0);
    pub const SABLE_BODY: Vec3 = Vec3::new(0.28, 0.20, 0.30);
    pub const SABLE_CREST: Vec3 = Vec3::new(1.00, 0.52, 0.16);
    pub const SABLE_CREST_EMISSIVE: (f32, f32, f32, f32) = (0.55, 0.22, 0.05, 1.0);
    pub const SABLE_EYE: Vec3 = Vec3::new(0.62, 0.95, 1.00);
    pub const SABLE_EYE_EMISSIVE: (f32, f32, f32, f32) = (0.25, 0.48, 0.58, 1.0);
    pub const THAL_SKIN: Vec3 = Vec3::new(0.22, 0.30, 0.22);
    pub const THAL_FIN: Vec3 = Vec3::new(0.38, 0.52, 0.42);
    pub const THAL_EYE: Vec3 = Vec3::new(1.00, 0.88, 0.45);
    pub const THAL_EYE_EMISSIVE: (f32, f32, f32, f32) = (0.28, 0.22, 0.06, 1.0);
}

pub mod apex {
    use bevy::prelude::*;
    pub const SKIN: Vec3 = Vec3::new(0.26, 0.19, 0.14);
    pub const FUR: Vec3 = Vec3::new(0.18, 0.13, 0.09);
    pub const EYE: Vec3 = Vec3::new(1.00, 0.48, 0.18);
    pub const EYE_EMISSIVE: (f32, f32, f32, f32) = (1.00, 0.28, 0.05, 1.0);
}

pub mod gathering {
    use bevy::prelude::*;
    pub const GRASS_ITEM: Vec3 = Vec3::new(0.50, 0.70, 0.26);
    pub const STONE_ITEM: Vec3 = Vec3::new(0.62, 0.58, 0.52);
    pub const BRANCH_ITEM: Vec3 = Vec3::new(0.46, 0.32, 0.18);
    pub const LOG_ITEM: Vec3 = Vec3::new(0.62, 0.46, 0.30);
    pub const PLANK_ITEM: Vec3 = Vec3::new(0.80, 0.62, 0.42);
}

pub mod building {
    use bevy::prelude::*;
    pub const LOG: Vec3 = Vec3::new(0.54, 0.40, 0.28);
    pub const STONE: Vec3 = Vec3::new(0.62, 0.58, 0.52);
    pub const GRASS: Vec3 = Vec3::new(0.64, 0.60, 0.28);
    pub const BRANCH: Vec3 = Vec3::new(0.42, 0.30, 0.20);
    pub const PLANK: Vec3 = Vec3::new(0.80, 0.62, 0.42);
    pub const CLOTH: Vec3 = Vec3::new(0.76, 0.40, 0.32);
    pub const PREVIEW_VALID: (f32, f32, f32, f32) = (0.25, 1.00, 0.35, 0.30);
    pub const PREVIEW_INVALID: (f32, f32, f32, f32) = (1.00, 0.28, 0.28, 0.30);
}

pub mod weather {
    use bevy::prelude::*;
    pub const RAIN: Vec3 = Vec3::new(0.72, 0.76, 0.82);
    pub const SNOW: Vec3 = Vec3::new(1.00, 0.98, 0.94);
    pub const OVERCAST_ZENITH: Vec3 = Vec3::new(0.32, 0.34, 0.40);
    pub const OVERCAST_HORIZON: Vec3 = Vec3::new(0.56, 0.58, 0.62);
}

pub mod ui {
    use bevy::prelude::*;
    pub const AMBER: Vec3 = Vec3::new(1.00, 0.76, 0.30);
    pub const AMBER_DIM: Vec3 = Vec3::new(1.00, 0.72, 0.30);
    pub const GLASS: (f32, f32, f32, f32) = (0.06, 0.05, 0.03, 0.92);
    pub const GLASS_BORDER: (f32, f32, f32, f32) = (1.00, 0.75, 0.35, 0.55);
    pub const TEXT_MAIN: Vec3 = Vec3::new(0.94, 0.92, 0.86);
    pub const TEXT_DIM: Vec3 = Vec3::new(0.76, 0.72, 0.66);
    pub const BTN_IDLE: (f32, f32, f32, f32) = (0.08, 0.07, 0.05, 0.85);
    pub const BTN_HOVER: (f32, f32, f32, f32) = (0.22, 0.16, 0.08, 0.95);
    pub const BTN_PRESSED: (f32, f32, f32, f32) = (0.38, 0.26, 0.10, 1.00);
    pub const BTN_DISABLED: (f32, f32, f32, f32) = (0.08, 0.08, 0.08, 0.55);
    pub const OK: Vec3 = Vec3::new(0.60, 0.90, 0.55);
    pub const NO: Vec3 = Vec3::new(0.92, 0.38, 0.30);
    pub const HEALTH_FILL: Vec3 = Vec3::new(0.92, 0.32, 0.26);
    pub const HEALTH_LOW: Vec3 = Vec3::new(0.92, 0.40, 0.26);
    pub const STAMINA_FILL: Vec3 = Vec3::new(0.38, 0.86, 0.46);
    pub const STAMINA_LOW: Vec3 = Vec3::new(0.88, 0.56, 0.16);
    pub const BAR_BACK: (f32, f32, f32, f32) = (0.0, 0.0, 0.0, 0.55);
    pub const MENU_BG: (f32, f32, f32, f32) = (0.02, 0.03, 0.05, 0.84);
}
