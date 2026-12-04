use std::collections::BTreeSet;

use super::growth_change::GrowthChange;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct AcceptedPrograms {
    programs: BTreeSet<String>,
}

impl AcceptedPrograms {
    pub fn new(programs: impl IntoIterator<Item = String>) -> Self {
        Self {
            programs: programs.into_iter().collect(),
        }
    }

    pub fn accepts(&self, rise: &GrowthChange) -> bool {
        self.programs.contains(rise.program())
    }
}
