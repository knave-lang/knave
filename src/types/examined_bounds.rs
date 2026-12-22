use super::ty::{Bound, Type};

#[derive(Default)]
pub(super) struct ExaminedBounds {
    path: Vec<(Bound, Type)>,
}

impl ExaminedBounds {
    const MAXIMUM_DEPTH: usize = 8;

    pub(super) fn repeats(&self, bound: &Bound, implementor: &Type) -> bool {
        self.path
            .iter()
            .any(|(examined, owner)| examined == bound && owner == implementor)
    }

    pub(super) fn is_at_its_maximum_depth(&self) -> bool {
        self.path.len() == Self::MAXIMUM_DEPTH
    }

    pub(super) fn enter(&mut self, bound: Bound, implementor: Type) {
        self.path.push((bound, implementor));
    }

    pub(super) fn leave(&mut self) {
        self.path.pop();
    }
}
