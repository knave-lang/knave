use std::collections::{BTreeMap, BTreeSet};

use super::unhashed_crate::UnhashedCrate;

#[derive(Default)]
pub struct ReportedUnits {
    pub hashed: BTreeSet<String>,
    pub compile_counts: BTreeMap<UnhashedCrate, usize>,
    pub path_packages: BTreeSet<String>,
}
