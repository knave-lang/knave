use crate::types::ty::Bound;

#[derive(Default)]
pub(in crate::types) struct VariableBounds {
    bounds: Vec<Bound>,
}

impl VariableBounds {
    pub(in crate::types) fn add(&mut self, bound: Bound) {
        match self.bounds.iter_mut().find(|known| **known == bound) {
            Some(known) => known.origins.inherit(bound.origins.as_slice()),
            None => self.bounds.push(bound),
        }
    }

    pub(super) fn absorb(&mut self, moved: Self) {
        moved.bounds.into_iter().for_each(|bound| self.add(bound));
    }

    pub(super) fn as_slice(&self) -> &[Bound] {
        &self.bounds
    }
}
