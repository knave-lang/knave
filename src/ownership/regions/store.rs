#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StoredPart {
    Whole,
    BeneathItsReference,
}

#[derive(Clone)]
pub(super) struct Store {
    pub target: usize,
    pub value: usize,
    pub part: StoredPart,
    pub crossed_references: usize,
    pub leading_references: usize,
}

impl Store {
    pub(super) fn complete(known: &mut Vec<Self>, others: Vec<Self>) {
        for other in others {
            if !known
                .iter()
                .any(|store| store.joins_the_arguments_of(&other))
            {
                known.push(other);
            }
        }
    }

    fn joins_the_arguments_of(&self, other: &Self) -> bool {
        (self.target, self.value) == (other.target, other.value)
    }
}
