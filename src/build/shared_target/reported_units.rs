use std::collections::{BTreeMap, BTreeSet};

use super::unhashed_crate::UnhashedCrate;

#[derive(Default)]
pub struct ReportedUnits {
    pub hashed: BTreeSet<String>,
    pub unhashed_crates: BTreeMap<UnhashedCrate, usize>,
    pub path_packages: BTreeSet<String>,
}
