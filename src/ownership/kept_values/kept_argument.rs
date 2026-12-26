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
impl KeptArgument {
    pub(super) fn of_call(calls_before: usize) -> Self {
        let source = crate::source::SourceId::new(0);
        let slot = ArgumentSlot {
            definition: BindingId::from_index(0),
            function: BindingId::from_index(1),
            position: 0,
            call_span: Span::new(source, 0..9),
            span: Span::new(source, 1..8),
        };
        Self { slot, calls_before }
    }

    pub(super) fn of_macro_call(calls_before: usize) -> Self {
        let mut argument = Self::of_call(calls_before);
        argument.slot.span = argument.slot.call_span;
        argument
    }
}

#[cfg(test)]
mod tests {
    use super::KeptArgument;
    use crate::source::{SourceId, Span};

    struct SpanFixture;

    impl SpanFixture {
        fn of(range: std::ops::Range<usize>) -> Span {
            Span::new(SourceId::new(0), range)
        }
    }

    #[test]
    fn a_written_argument_holds_each_place_inside_it() {
        let argument = KeptArgument::of_call(0);
        assert!(argument.holds(SpanFixture::of(3..4)));
        assert!(!argument.holds(SpanFixture::of(0..9)));
    }

    #[test]
    fn an_argument_a_macro_writes_holds_the_macro_call_alone() {
        let argument = KeptArgument::of_macro_call(0);
        assert!(argument.holds(SpanFixture::of(0..9)));
        assert!(!argument.holds(SpanFixture::of(3..4)));
    }
}
