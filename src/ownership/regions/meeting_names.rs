use rustc_hash::{FxHashMap, FxHashSet};

use super::placement::Placement;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct MeetingNames {
    origins: FxHashMap<BindingId, BindingId>,
    values: FxHashSet<BindingId>,
    results: FxHashSet<BindingId>,
    held: FxHashSet<BindingId>,
    closures: FxHashSet<BindingId>,
    held_results: Placement,
}

impl MeetingNames {
    pub(super) fn new(aliases: &LetAliases) -> Self {
        Self {
            origins: aliases.origins(),
            values: FxHashSet::default(),
            results: FxHashSet::default(),
            held: FxHashSet::default(),
            closures: Self::closures(aliases),
            held_results: Placement::Alone,
        }
    }

    fn closures(aliases: &LetAliases) -> FxHashSet<BindingId> {
        (aliases.entries())
            .filter(|(_, bound)| matches!(bound.kind, TypedExprKind::Fn(_)))
            .map(|(name, _)| name)
            .collect()
    }

    pub(super) fn count(&self) -> usize {
        self.values.len()
            + self.results.len()
            + usize::from(self.held_results == Placement::Meeting)
    }

    pub(super) fn hold(&mut self, local: BindingId, placement: Placement) {
        self.held.insert(self.origin(local));
        self.place(local, placement);
    }

    pub(super) fn place(&mut self, local: BindingId, placement: Placement) {
        if placement == Placement::Meeting {
            self.values.insert(local);
        }
    }

    pub(super) fn place_results(&mut self, function: &TypedExpr, placement: Placement) {
        if placement == Placement::Alone {
            return;
        }
        match function.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_)) => {}
            TypedExprKind::Leaf(TypedLeaf::Local(local))
                if self.closures.contains(&self.origin(local)) =>
            {
                self.results.insert(self.origin(local));
            }
            _ => self.held_results = Placement::Meeting,
        }
    }

    fn origin(&self, local: BindingId) -> BindingId {
        self.origins.get(&local).copied().unwrap_or(local)
    }

    pub(super) fn placement_of(&self, local: BindingId) -> Placement {
        Self::placement_in(&self.values, local)
    }

    pub(super) fn placement_of_results(&self, closure: BindingId) -> Placement {
        if self.held.contains(&closure) {
            self.held_results
                .or(Self::placement_in(&self.results, closure))
        } else {
            Self::placement_in(&self.results, closure)
        }
    }

    fn placement_in(meeting: &FxHashSet<BindingId>, name: BindingId) -> Placement {
        if meeting.contains(&name) {
            Placement::Meeting
        } else {
            Placement::Alone
        }
    }
}
