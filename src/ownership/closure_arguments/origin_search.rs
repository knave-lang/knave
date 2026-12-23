use rustc_hash::FxHashSet;

use super::binding_source::BindingSource;
use super::closure_results::ClosureResults;
use super::enclosing_bodies::EnclosingBodies;
use super::held_path::HeldPath;
use super::returned_borrows::ReturnedBorrows;
use super::short_borrow::ShortBorrow;
use crate::core::BindingId;
use crate::ownership::loans::{BorrowOrigin, HeldRole, HeldValue};
use crate::types::TypedExpr;

pub struct OriginSearch<'s, 'w> {
    bodies: &'s EnclosingBodies<'w>,
    results: &'s ClosureResults<'w>,
    followed: ReturnedBorrows<'w>,
    lasting: FxHashSet<BindingId>,
    visited: FxHashSet<(BindingId, HeldRole)>,
}

impl<'s, 'w> OriginSearch<'s, 'w> {
    pub fn new(
        bodies: &'s EnclosingBodies<'w>,
        results: &'s ClosureResults<'w>,
        lasting: FxHashSet<BindingId>,
    ) -> Self {
        Self {
            bodies,
            results,
            followed: ReturnedBorrows::default(),
            lasting,
            visited: FxHashSet::default(),
        }
    }

    pub fn first_short_of(mut self, closure: &'w TypedExpr) -> Option<ShortBorrow> {
        self.first_short_returned(&HeldPath::default(), self.results.returned(closure))
    }

    fn first_short_returned(
        &mut self,
        path: &HeldPath,
        returned: ReturnedBorrows<'w>,
    ) -> Option<ShortBorrow> {
        let origins = returned.origins();
        self.followed.join(returned);
        self.first_short_along(path, origins)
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
        if !self.visited.insert((value.binding(), value.role())) {
            return None;
        }
        match value.role() {
            HeldRole::Value | HeldRole::Computing => self.short_behind(path, value),
            HeldRole::CallResult => self.first_short_returned(
                &path.through(value),
                self.results.returned_by_local(value.binding()),
            ),
        }
    }

    fn short_behind(&mut self, path: &HeldPath, value: HeldValue) -> Option<ShortBorrow> {
        let binding = value.binding();
        match self.bodies.source(value) {
            BindingSource::Parameter(span) => {
                (!self.lasting.contains(&binding)).then_some(ShortBorrow::Parameter(span))
            }
            BindingSource::Origins(mut origins) => {
                origins.extend(self.followed.origins_within(value));
                self.first_short_along(&path.through(value), origins)
            }
            BindingSource::Unknown => None,
        }
    }
}
