use rustc_hash::{FxHashMap, FxHashSet};

use super::move_problem::MoveProblem;
use super::moved_place::MovedPlace;
use super::moved_use::MovedUse;
use super::moved_values::MoveSite;
use super::moving_read::MovingRead;
use super::pending_diagnostic::PendingDiagnostic;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

#[derive(Default)]
pub struct BoundFieldMoves {
    bound_names: FxHashMap<Span, BindingId>,
    moved_names: FxHashSet<BindingId>,
}

impl BoundFieldMoves {
    pub fn bind(&mut self, value: Span, name: BindingId) {
        self.bound_names.insert(value, name);
    }

    pub fn record_move(&mut self, name: BindingId) {
        self.moved_names.insert(name);
    }

    pub fn record_moved_again(&mut self, earlier: Option<MoveSite>) {
        let bound = earlier.and_then(|site| self.bound_names.get(&site.span()).copied());
        self.moved_names.extend(bound);
    }

    pub fn field_site(&self, read: MovingRead, moved: MovedPlace) -> MoveSite {
        let place = if self.bound_names.contains_key(&read.span()) {
            moved
        } else {
            moved.owned()
        };
        MoveSite::Field { read, place }
    }

    pub fn offer(
        &self,
        moved_use: &MovedUse,
        offered: Diagnostic,
        owned: impl FnOnce(&MoveSite) -> Diagnostic,
    ) -> PendingDiagnostic {
        let (site, used) = (moved_use.site(), moved_use.used().place.root);
        match self.owned_site(site) {
            Some((bound, owned_site)) => {
                let owned = owned(&owned_site);
                PendingDiagnostic::BorrowOffered {
                    offered,
                    owned,
                    bound,
                    moved: site.read(),
                    used,
                }
            }
            None => PendingDiagnostic::Final(MoveProblem {
                diagnostic: offered,
                moved: Some(site.read()),
                used: Some(used),
                is_decided: site.is_decided(),
            }),
        }
    }

    pub fn settle(self, pending: Vec<PendingDiagnostic>) -> Vec<MoveProblem> {
        let moved_names = &self.moved_names;
        pending
            .into_iter()
            .map(|diagnostic| diagnostic.settled(moved_names))
            .collect()
    }

    fn owned_site(&self, site: &MoveSite) -> Option<(BindingId, MoveSite)> {
        let MoveSite::Field { read, place } = site else {
            return None;
        };
        let bound = *self.bound_names.get(&read.span())?;
        let place = place.clone().owned();
        Some((bound, MoveSite::Field { read: *read, place }))
    }
}
