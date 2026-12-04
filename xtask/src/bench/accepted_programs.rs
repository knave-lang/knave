use std::collections::BTreeSet;

use super::rise::Rise;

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

    pub fn accepts(&self, rise: &Rise) -> bool {
        self.programs.contains(rise.program())
    }
}
