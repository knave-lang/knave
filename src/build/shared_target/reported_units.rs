use std::collections::{BTreeMap, BTreeSet};

use super::crate_units::CrateUnits;
use super::unhashed_crate::UnhashedCrate;

#[derive(Default)]
pub struct ReportedUnits {
    pub hashed: CrateUnits,
    pub unhashed_crates: BTreeMap<UnhashedCrate, usize>,
    pub path_packages: BTreeSet<String>,
}
