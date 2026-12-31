use std::collections::BTreeSet;

#[derive(Clone, Default)]
pub struct CrateUnits {
    pub fresh: BTreeSet<String>,
    pub other: BTreeSet<String>,
}

impl CrateUnits {
    pub fn contains(&self, unit: &str) -> bool {
        self.fresh.contains(unit) || self.other.contains(unit)
    }
}
