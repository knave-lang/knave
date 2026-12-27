#[derive(Clone)]
pub(super) struct Store {
    pub target: usize,
    pub value: usize,
    pub crossed_references: usize,
    pub leading_references: usize,
}

impl Store {
    pub(super) fn joins_the_arguments_of(&self, other: &Self) -> bool {
        (self.target, self.value) == (other.target, other.value)
    }
}
