use rustc_hash::FxHashSet;

use super::binding_source::BindingSource;
use super::enclosing_bodies::EnclosingBodies;
use super::held_path::HeldPath;
use super::returned_borrows::ReturnedBorrows;
use super::short_borrow::ShortBorrow;
use crate::core::BindingId;
use crate::ownership::loans::{BorrowOrigin, HeldValue};

pub struct OriginSearch<'s, 'w> {
    bodies: &'s EnclosingBodies<'w>,
    returned: ReturnedBorrows<'w>,
    lasting: FxHashSet<BindingId>,
    visited: FxHashSet<BindingId>,
}

impl<'s, 'w> OriginSearch<'s, 'w> {
    pub fn new(
        bodies: &'s EnclosingBodies<'w>,
        returned: ReturnedBorrows<'w>,
        lasting: FxHashSet<BindingId>,
    ) -> Self {
        Self {
            bodies,
            returned,
            lasting,
            visited: FxHashSet::default(),
        }
    }

    pub fn first_short(mut self) -> Option<ShortBorrow> {
        self.first_short_along(&HeldPath::default(), self.returned.origins())
    }

    fn first_short_along(
        &mut self,
        path: &HeldPath,
        origins: Vec<BorrowOrigin>,
    ) -> Option<ShortBorrow> {
        origins.into_iter().find_map(|origin| match origin {
            BorrowOrigin::Lent(root, layer) => self
                .bodies
                .dropped(root)
                .filter(|_| path.reaches(layer))
                .map(ShortBorrow::Dropped),
            BorrowOrigin::Held(value) => self.short_held_by(path, value),
        })
    }

    fn short_held_by(&mut self, path: &HeldPath, value: HeldValue) -> Option<ShortBorrow> {
        let binding = value.binding();
        if !self.visited.insert(binding) {
            return None;
        }
        match self.bodies.source(value) {
            BindingSource::Parameter(span) => {
                (!self.lasting.contains(&binding)).then_some(ShortBorrow::Parameter(span))
            }
            BindingSource::Origins(mut origins) => {
                origins.extend(self.returned.origins_within(value));
                self.first_short_along(&path.through(value), origins)
            }
            BindingSource::Unknown => None,
        }
    }
}
