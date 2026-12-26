use super::place_access::PlaceAccess;
use crate::core::{BindingArena, BindingId};
use crate::source::{SourceMap, Span, TextPosition};

pub struct LoanNames<'n> {
    bindings: &'n BindingArena,
    sources: &'n SourceMap,
}

impl<'n> LoanNames<'n> {
    pub fn new(bindings: &'n BindingArena, sources: &'n SourceMap) -> Self {
        Self { bindings, sources }
    }

    pub fn bindings(&self) -> &'n BindingArena {
        self.bindings
    }

    pub fn name(&self, binding: BindingId) -> &'n str {
        self.bindings.get(binding).name()
    }

    pub fn access(&self, access: &PlaceAccess) -> String {
        format!(
            "{} {} `{}`",
            self.position(access.span()),
            access.kind().verb(),
            access.place().named(self.bindings())
        )
    }

    pub fn position(&self, span: Span) -> TextPosition {
        self.sources.locations().start_of(span)
    }
}
