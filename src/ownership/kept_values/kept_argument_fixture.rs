use super::kept_argument::{ArgumentSlot, KeptArgument};
use crate::core::BindingId;
use crate::source::{SourceId, Span};

pub(super) struct KeptArgumentFixture;

impl KeptArgumentFixture {
    pub(super) fn of_call(calls_before: usize) -> KeptArgument {
        KeptArgument::new(Self::slot_at(Self::span(1..8)), calls_before)
    }

    pub(super) fn of_macro_call(calls_before: usize) -> KeptArgument {
        KeptArgument::new(Self::slot_at(Self::call_span()), calls_before)
    }

    fn slot_at(span: Span) -> ArgumentSlot {
        ArgumentSlot {
            definition: BindingId::from_index(0),
            function: BindingId::from_index(1),
            position: 0,
            call_span: Self::call_span(),
            span,
        }
    }

    fn call_span() -> Span {
        Self::span(0..9)
    }

    pub(super) fn span(range: std::ops::Range<usize>) -> Span {
        Span::new(SourceId::new(0), range)
    }
}
