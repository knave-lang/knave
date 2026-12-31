use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct KeptArgument {
    slot: ArgumentSlot,
    calls_before: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ArgumentSlot {
    pub(super) definition: BindingId,
    pub(super) function: BindingId,
    pub(super) position: usize,
    pub(super) call_span: Span,
    pub(super) span: Span,
}

impl KeptArgument {
    pub(super) fn new(slot: ArgumentSlot, calls_before: usize) -> Self {
        Self { slot, calls_before }
    }

    pub(super) fn holds(&self, span: Span) -> bool {
        let ArgumentSlot {
            span: argument,
            call_span,
            ..
        } = self.slot;
        let is_written_by_a_macro = argument == call_span;
        argument == span || (!is_written_by_a_macro && argument.contains(span))
    }
}

#[cfg(test)]
mod tests {
    use super::super::kept_argument_fixture::KeptArgumentFixture;

    #[test]
    fn a_written_argument_holds_each_place_inside_it() {
        let argument = KeptArgumentFixture::of_call(0);
        assert!(argument.holds(KeptArgumentFixture::span(3..4)));
        assert!(!argument.holds(KeptArgumentFixture::span(0..9)));
    }

    #[test]
    fn an_argument_a_macro_writes_holds_the_macro_call_alone() {
        let argument = KeptArgumentFixture::of_macro_call(0);
        assert!(argument.holds(KeptArgumentFixture::span(0..9)));
        assert!(!argument.holds(KeptArgumentFixture::span(3..4)));
    }
}
