use rustc_hash::FxHashSet;

pub(super) struct SharingPositions {
    whole: FxHashSet<usize>,
    beneath_a_reference: FxHashSet<usize>,
}

impl SharingPositions {
    pub(super) fn whole(positions: FxHashSet<usize>) -> Self {
        Self {
            whole: positions,
            beneath_a_reference: FxHashSet::default(),
        }
    }

    pub(super) fn leaving_the_outer_reference_of(self, positions: FxHashSet<usize>) -> Self {
        Self {
            beneath_a_reference: positions,
            ..self
        }
    }

    pub(super) fn include(&self, position: usize) -> bool {
        self.whole.contains(&position)
    }

    pub(super) fn leave_out_the_outer_reference_of(&self, position: usize) -> bool {
        self.beneath_a_reference.contains(&position)
    }
}
