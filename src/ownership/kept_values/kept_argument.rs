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
