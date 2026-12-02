//! Tuning-структуры: ствол, корни, ветви, возраст, forest profile.

use bevy::prelude::*;

// ==================== TRUNK / ROOT / BRANCH ====================

#[derive(Clone)]
pub struct TrunkTuning {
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
}

impl Default for TrunkTuning {
    fn default() -> Self {
        Self {
            height: 10.0,
            base_radius: 0.5,
            top_radius: 0.2,
            radial_segments: 12,
            vertical_segments: 10,
            taper_power: 1.2,
            bend: 0.3,
            bend_frequency: 1.7,
            radius_noise: 0.12,
            twist: 0.15,
            flare_radius: 0.35,
            flare_height: 0.18,
        }
    }
}

#[derive(Clone)]
pub struct RootTuning {
    pub count: u32,
    pub length: f32,
    pub width: f32,
    pub height: f32,
    pub droop: f32,
}

#[derive(Clone)]
pub struct BranchTuning {
    pub tier_count: u32,
    pub per_tier: u32,
    pub first_tier_height: f32,
    pub last_tier_height: f32,
    pub first_tier_length: f32,
    pub last_tier_length: f32,
    pub base_radius: f32,
    pub tip_radius: f32,
    pub spread: f32,
    pub curve_up: f32,
    pub bend_side_amount: f32,
    pub sub_count: u32,
    pub sub_length: f32,
    pub sub_base_radius: f32,
    pub sub_tip_radius: f32,
    pub radial_segments: usize,
    pub vertical_segments: usize,
    pub phase_offset: f32,
    pub angle_jitter: f32,
}

// ==================== SPECIES ====================

#[derive(Clone)]
pub struct SpeciesTuning {
    pub trunk: TrunkTuning,
    pub roots: Option<RootTuning>,
    pub branches: Option<BranchTuning>,

    pub foliage_radius: f32,
    pub foliage_small_radius: f32,
    pub crown_flatten: f32,
    pub crown_clusters: u32,

    pub trunk_count: u32,
    pub trunk_tilt: f32,

    pub blade_length: f32,
    pub blade_count: u32,
    pub frond_count: u32,
    pub frond_length: f32,
    pub frond_width: f32,
    pub frond_droop: f32,

    pub species_scale: f32,
    pub collider_radius: f32,
    pub sway: f32,
    pub width_squeeze: f32,
}

impl SpeciesTuning {
    /// Дуб-великан. Высокий ствол, широкая раскидистая крона из
    /// множества мелких «пучков листвы».
    pub fn quercus() -> Self {
        Self {
            trunk: TrunkTuning {
                height: 8.5,
                base_radius: 0.95,
                top_radius: 0.38,
                radial_segments: 16,
                vertical_segments: 16,
                taper_power: 1.15,
                bend: 0.45,
                bend_frequency: 1.2,
                radius_noise: 0.15,
                twist: 0.10,
                flare_radius: 0.75,
                flare_height: 0.22,
            },
            roots: Some(RootTuning {
                count: 6,
                length: 1.8,
                width: 1.0,
                height: 0.5,
                droop: 0.10,
            }),
            branches: Some(BranchTuning {
                tier_count: 2,
                per_tier: 6,
                first_tier_height: 0.40,
                last_tier_height: 0.70,
                first_tier_length: 5.5,
                last_tier_length: 4.0,
                base_radius: 0.36,
                tip_radius: 0.08,
                spread: 0.42,
                curve_up: 0.20,
                bend_side_amount: 0.20,
                sub_count: 2,
                sub_length: 2.0,
                sub_base_radius: 0.13,
                sub_tip_radius: 0.035,
                radial_segments: 10,
                vertical_segments: 6,
                phase_offset: 0.0,
                angle_jitter: 0.40,
            }),
            // Более широкие и плоские пучки для раскидистой кроны.
            foliage_radius: 0.85,
            foliage_small_radius: 0.55,
            crown_flatten: 0.55,
            crown_clusters: 24,
            trunk_count: 2,
            trunk_tilt: 0.08,
            blade_length: 0.0,
            blade_count: 0,
            frond_count: 0,
            frond_length: 0.0,
            frond_width: 0.0,
            frond_droop: 0.0,
            species_scale: 1.05,
            collider_radius: 1.0,
            sway: 0.005,
            width_squeeze: 1.0,
        }
    }

    /// Сосна. Высокий ствол, 7 ярусов коротких веток, плотная
    /// конусная крона.
    pub fn pinus() -> Self {
        Self {
            trunk: TrunkTuning {
                height: 14.0,
                base_radius: 0.55,
                top_radius: 0.16,
                radial_segments: 14,
                vertical_segments: 18,
                taper_power: 1.35,
                bend: 0.12,
                bend_frequency: 0.9,
                radius_noise: 0.10,
                twist: 0.05,
                flare_radius: 0.30,
                flare_height: 0.12,
            },
            roots: None,
            branches: Some(BranchTuning {
                tier_count: 7, // больше ярусов — лучше силуэт
                per_tier: 6,   // 6 веток на ярус
                first_tier_height: 0.22,
                last_tier_height: 0.90,
                first_tier_length: 3.0,
                last_tier_length: 0.9,
                base_radius: 0.14,
                tip_radius: 0.04,
                spread: 0.06,
                curve_up: -0.12,
                bend_side_amount: 0.10,
                sub_count: 0,
                sub_length: 0.0,
                sub_base_radius: 0.0,
                sub_tip_radius: 0.0,
                radial_segments: 8,
                vertical_segments: 6,
                phase_offset: 0.4,
                angle_jitter: 0.30,
            }),
            foliage_radius: 0.75,
            foliage_small_radius: 0.45,
            crown_flatten: 0.55, // сильнее сплющены — «лапы»
            crown_clusters: 0,
            trunk_count: 1,
            trunk_tilt: 0.0,
            blade_length: 0.0,
            blade_count: 0,
            frond_count: 0,
            frond_length: 0.0,
            frond_width: 0.0,
            frond_droop: 0.0,
            species_scale: 1.0,
            collider_radius: 0.62,
            sway: 0.003,
            width_squeeze: 1.0,
        }
    }

    /// Берёза — тонкий ствол, лёгкая, полупрозрачная крона.
    pub fn betula() -> Self {
        Self {
            trunk: TrunkTuning {
                height: 12.0,
                base_radius: 0.22,
                top_radius: 0.08,
                radial_segments: 12,
                vertical_segments: 16,
                taper_power: 1.05,
                bend: 0.30,
                bend_frequency: 2.1,
                radius_noise: 0.10,
                twist: 0.20,
                flare_radius: 0.10,
                flare_height: 0.10,
            },
            roots: None,
            branches: Some(BranchTuning {
                tier_count: 2,
                per_tier: 5,
                first_tier_height: 0.55,
                last_tier_height: 0.82,
                first_tier_length: 2.2,
                last_tier_length: 1.6,
                base_radius: 0.10,
                tip_radius: 0.035,
                spread: 0.55,
                curve_up: 0.45,
                bend_side_amount: 0.15,
                sub_count: 1,
                sub_length: 1.1,
                sub_base_radius: 0.05,
                sub_tip_radius: 0.02,
                radial_segments: 8,
                vertical_segments: 5,
                phase_offset: 0.0,
                angle_jitter: 0.35,
            }),
            foliage_radius: 0.55,
            foliage_small_radius: 0.35,
            crown_flatten: 0.80,
            crown_clusters: 0,
            trunk_count: 5,
            trunk_tilt: 0.07,
            blade_length: 0.06,
            blade_count: 0,
            frond_count: 0,
            frond_length: 0.0,
            frond_width: 0.0,
            frond_droop: 0.0,
            species_scale: 1.0,
            collider_radius: 0.24,
            sway: 0.010,
            width_squeeze: 1.0,
        }
    }

    /// Пальма — одиночная, веер широких листьев сверху.
    pub fn palmus() -> Self {
        Self {
            trunk: TrunkTuning {
                height: 13.0,
                base_radius: 0.34,
                top_radius: 0.22,
                radial_segments: 14,
                vertical_segments: 16,
                taper_power: 1.10,
                bend: 0.45,
                bend_frequency: 0.7,
                radius_noise: 0.10,
                twist: 0.05,
                flare_radius: 0.25,
                flare_height: 0.15,
            },
            roots: Some(RootTuning {
                count: 4,
                length: 0.8,
                width: 0.5,
                height: 0.25,
                droop: 0.05,
            }),
            branches: None,
            foliage_radius: 0.0,
            foliage_small_radius: 0.0,
            crown_flatten: 1.0,
            crown_clusters: 0,
            trunk_count: 1,
            trunk_tilt: 0.0,
            blade_length: 0.0,
            blade_count: 0,
            frond_count: 12,
            frond_length: 4.2,
            frond_width: 1.0,
            frond_droop: 0.28,
            species_scale: 1.0,
            collider_radius: 0.45,
            sway: 0.006,
            width_squeeze: 1.0,
        }
    }

    /// Литодендрон — низкое «каменное дерево».
    pub fn lithodendron() -> Self {
        Self {
            trunk: TrunkTuning {
                height: 1.8,
                base_radius: 0.32,
                top_radius: 0.24,
                radial_segments: 12,
                vertical_segments: 8,
                taper_power: 0.9,
                bend: 0.10,
                bend_frequency: 1.5,
                radius_noise: 0.20,
                twist: 0.0,
                flare_radius: 0.18,
                flare_height: 0.22,
            },
            roots: None,
            branches: Some(BranchTuning {
                tier_count: 1,
                per_tier: 7,
                first_tier_height: 0.15,
                last_tier_height: 0.30,
                first_tier_length: 0.5,
                last_tier_length: 0.4,
                base_radius: 0.10,
                tip_radius: 0.03,
                spread: 0.35,
                curve_up: 0.30,
                bend_side_amount: 0.15,
                sub_count: 0,
                sub_length: 0.0,
                sub_base_radius: 0.0,
                sub_tip_radius: 0.0,
                radial_segments: 6,
                vertical_segments: 5,
                phase_offset: 0.0,
                angle_jitter: 0.40,
            }),
            foliage_radius: 0.30,
            foliage_small_radius: 0.20,
            crown_flatten: 0.90,
            crown_clusters: 0,
            trunk_count: 1,
            trunk_tilt: 0.0,
            blade_length: 0.06,
            blade_count: 0,
            frond_count: 0,
            frond_length: 0.0,
            frond_width: 0.0,
            frond_droop: 0.0,
            species_scale: 1.0,
            collider_radius: 0.35,
            sway: 0.002,
            width_squeeze: 1.0,
        }
    }

    /// Фунгодендрон — широкий «зонт» из грибной шляпки.
    pub fn fungodendron() -> Self {
        Self {
            trunk: TrunkTuning {
                height: 7.5,
                base_radius: 0.75,
                top_radius: 0.52,
                radial_segments: 16,
                vertical_segments: 16,
                taper_power: 0.85,
                bend: 0.40,
                bend_frequency: 0.8,
                radius_noise: 0.18,
                twist: 0.15,
                flare_radius: 0.60,
                flare_height: 0.22,
            },
            roots: Some(RootTuning {
                count: 7,
                length: 1.8,
                width: 1.1,
                height: 0.55,
                droop: 0.15,
            }),
            branches: None,
            foliage_radius: 2.0,
            foliage_small_radius: 1.3,
            crown_flatten: 0.22,
            crown_clusters: 0,
            trunk_count: 1,
            trunk_tilt: 0.0,
            blade_length: 0.14,
            blade_count: 0,
            frond_count: 0,
            frond_length: 0.0,
            frond_width: 0.0,
            frond_droop: 0.0,
            species_scale: 1.0,
            collider_radius: 0.8,
            sway: 0.004,
            width_squeeze: 1.0,
        }
    }

    /// Кристаллофит — «каменный цветок» из лепестков.
    pub fn crystallophytum() -> Self {
        Self {
            trunk: TrunkTuning {
                height: 1.8,
                base_radius: 0.16,
                top_radius: 0.10,
                radial_segments: 10,
                vertical_segments: 8,
                taper_power: 1.0,
                bend: 0.08,
                bend_frequency: 2.5,
                radius_noise: 0.25,
                twist: 0.0,
                flare_radius: 0.10,
                flare_height: 0.15,
            },
            roots: None,
            branches: None,
            foliage_radius: 0.45,
            foliage_small_radius: 0.32,
            crown_flatten: 0.85,
            crown_clusters: 0,
            trunk_count: 1,
            trunk_tilt: 0.0,
            blade_length: 0.09,
            blade_count: 6,
            frond_count: 0,
            frond_length: 0.0,
            frond_width: 0.0,
            frond_droop: 0.0,
            species_scale: 1.0,
            collider_radius: 0.16,
            sway: 0.008,
            width_squeeze: 1.0,
        }
    }
}

// ==================== FOREST PROFILE ====================

#[derive(Clone, Copy, Debug)]
pub struct ForestProfile {
    pub canopy_density: f32,
    pub canopy_spacing: f32,
    pub understory_density: f32,
    pub shrub_density: f32,
    pub ground_density: f32,
    pub clearing_strength: f32,
    pub glow_density: f32,
    pub deadwood_density: f32,
    /// NEW: доля папоротников в подлеске [0..1].
    pub fern_ratio: f32,
}

impl ForestProfile {
    pub fn dense() -> Self {
        Self {
            canopy_density: 0.50,
            canopy_spacing: 9.0,
            understory_density: 0.32,
            shrub_density: 0.42,
            ground_density: 1.00,
            clearing_strength: 0.35,
            glow_density: 0.15,
            deadwood_density: 0.30,
            fern_ratio: 0.55,
        }
    }

    pub fn open() -> Self {
        Self {
            canopy_density: 0.18,
            canopy_spacing: 16.0,
            understory_density: 0.10,
            shrub_density: 0.28,
            ground_density: 0.85,
            clearing_strength: 0.85,
            glow_density: 0.05,
            deadwood_density: 0.20,
            fern_ratio: 0.30,
        }
    }

    /// Открытая саванна: редкие деревья, кустарники и мало валежника.
    pub fn savanna() -> Self {
        Self {
            canopy_density: 0.42,
            canopy_spacing: 19.0,
            understory_density: 0.025,
            shrub_density: 0.38,
            ground_density: 1.0,
            clearing_strength: 0.45,
            glow_density: 0.0,
            deadwood_density: 0.04,
            fern_ratio: 0.05,
        }
    }

    pub fn mixed() -> Self {
        Self {
            canopy_density: 0.32,
            canopy_spacing: 12.0,
            understory_density: 0.20,
            shrub_density: 0.32,
            ground_density: 0.95,
            clearing_strength: 0.55,
            glow_density: 0.08,
            deadwood_density: 0.22,
            fern_ratio: 0.45,
        }
    }
}

// ==================== TREE TUNING ====================

#[derive(Resource, Clone)]
pub struct TreeTuning {
    pub global_scale: f32,
    pub quercus: SpeciesTuning,
    pub pinus: SpeciesTuning,
    pub betula: SpeciesTuning,
    pub palmus: SpeciesTuning,
    pub lithodendron: SpeciesTuning,
    pub fungodendron: SpeciesTuning,
    pub crystallophytum: SpeciesTuning,
}

impl Default for TreeTuning {
    fn default() -> Self {
        Self {
            global_scale: 1.0,
            quercus: SpeciesTuning::quercus(),
            pinus: SpeciesTuning::pinus(),
            betula: SpeciesTuning::betula(),
            palmus: SpeciesTuning::palmus(),
            lithodendron: SpeciesTuning::lithodendron(),
            fungodendron: SpeciesTuning::fungodendron(),
            crystallophytum: SpeciesTuning::crystallophytum(),
        }
    }
}

// ==================== VEG CONFIG ====================

#[derive(Resource)]
pub struct VegConfig {
    pub tree_cell: f32,
    pub base_density: f32,
    pub max_density: f32,
    pub tree_max_elevation: f32,
    pub tree_max_slope: f32,
    pub grove_freq: f64,
    pub grove_min: f32,
    pub grove_max: f32,
    pub species_blend: f32,
    pub bush_cell: f32,
    pub bush_density_base: f32,
    pub bush_edge_boost: f32,

    pub age_giant_frac: f32,
    pub age_mature_frac: f32,
    pub age_mid_frac: f32,
    pub age_young_frac: f32,

    pub age_giant_scale: (f32, f32),
    pub age_mature_scale: (f32, f32),
    pub age_mid_scale: (f32, f32),
    pub age_young_scale: (f32, f32),
    pub age_sapling_scale: (f32, f32),

    pub fallen_trunk_chance: f32,
}

impl Default for VegConfig {
    fn default() -> Self {
        Self {
            tree_cell: 6.5,
            base_density: 0.72,
            max_density: 0.55,
            tree_max_elevation: 3500.0,
            tree_max_slope: 0.55,
            grove_freq: 0.00022,
            grove_min: 0.30,
            grove_max: 0.55,
            species_blend: 0.7,
            bush_cell: 5.0,
            bush_density_base: 0.06,
            bush_edge_boost: 0.12,

            age_giant_frac: 0.05,
            age_mature_frac: 0.20,
            age_mid_frac: 0.40,
            age_young_frac: 0.25,

            age_giant_scale: (1.7, 2.3),
            age_mature_scale: (1.15, 1.5),
            age_mid_scale: (0.85, 1.15),
            age_young_scale: (0.50, 0.80),
            age_sapling_scale: (0.22, 0.45),

            fallen_trunk_chance: 0.04,
        }
    }
}

impl VegConfig {
    pub fn age_scale(&self, roll: f32) -> (f32, bool) {
        let mut acc = 0.0;
        acc += self.age_giant_frac;
        if roll < acc {
            return (lerp_range(self.age_giant_scale, roll / acc), false);
        }
        acc += self.age_mature_frac;
        if roll < acc {
            let t = (roll - self.age_giant_frac) / self.age_mature_frac;
            return (lerp_range(self.age_mature_scale, t), false);
        }
        acc += self.age_mid_frac;
        if roll < acc {
            let t = (roll - self.age_giant_frac - self.age_mature_frac) / self.age_mid_frac;
            return (lerp_range(self.age_mid_scale, t), false);
        }
        acc += self.age_young_frac;
        if roll < acc {
            let t = (roll - self.age_giant_frac - self.age_mature_frac - self.age_mid_frac)
                / self.age_young_frac;
            return (lerp_range(self.age_young_scale, t), false);
        }
        let t = (roll - acc) / (1.0 - acc).max(0.001);
        (lerp_range(self.age_sapling_scale, t), true)
    }
}

#[inline]
fn lerp_range(r: (f32, f32), t: f32) -> f32 {
    r.0 + (r.1 - r.0) * t.clamp(0.0, 1.0)
}
