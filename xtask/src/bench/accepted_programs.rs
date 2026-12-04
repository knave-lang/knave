use std::collections::BTreeSet;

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

    pub fn accepts(&self, program: &str) -> bool {
        self.programs.contains(program)
    }
}
