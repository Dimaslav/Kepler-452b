//! TreeSpecies и привязка к SpeciesTuning.

use super::tuning::{SpeciesTuning, TreeTuning};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TreeSpecies {
    Quercus,
    Pinus,
    Betula,
    Palmus,
    Lithodendron,
    Fungodendron,
    Crystallophytum,
}

impl TreeSpecies {
    pub(super) fn tuning<'a>(&self, tuning: &'a TreeTuning) -> &'a SpeciesTuning {
        match self {
            TreeSpecies::Quercus => &tuning.quercus,
            TreeSpecies::Pinus => &tuning.pinus,
            TreeSpecies::Betula => &tuning.betula,
            TreeSpecies::Palmus => &tuning.palmus,
            TreeSpecies::Lithodendron => &tuning.lithodendron,
            TreeSpecies::Fungodendron => &tuning.fungodendron,
            TreeSpecies::Crystallophytum => &tuning.crystallophytum,
        }
    }
}
