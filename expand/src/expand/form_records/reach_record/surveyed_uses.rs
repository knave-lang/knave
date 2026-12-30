use rustc_hash::FxHashSet;

use crate::source::{SourceId, Span};

pub struct SurveyedUses {
    pub(super) importers: FxHashSet<Span>,
    pub(super) hiding: FxHashSet<Span>,
    pub(super) unread: Vec<SourceId>,
}

impl SurveyedUses {
    pub fn are_in(&self, form: Span) -> bool {
        self.importers.contains(&form)
    }

    pub fn hide_names_by_error_at(&self, place: Span) -> bool {
        self.unread.contains(&place.source()) || self.hiding.iter().any(|form| form.contains(place))
    }
}
