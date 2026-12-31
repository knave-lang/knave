use rustc_hash::FxHashSet;

use super::{DefinitionReach, ReachNode};
use crate::source::{SourceId, Span};

pub struct HiddenNames {
    pub(super) hiding: FxHashSet<Span>,
    pub(super) unread: Vec<SourceId>,
    pub(super) unknown: Vec<ReachNode>,
}

impl HiddenNames {
    pub fn are_hidden_by_error_at(&self, place: Span) -> bool {
        self.unread.contains(&place.source()) || self.hiding.iter().any(|form| form.contains(place))
    }

    pub fn causes_in(&self, reach: &DefinitionReach) -> Option<FxHashSet<ReachNode>> {
        (!self.unknown.is_empty()).then(|| reach.reached_from(self.unknown.clone()))
    }
}
