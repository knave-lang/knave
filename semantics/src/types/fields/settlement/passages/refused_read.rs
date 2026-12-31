use crate::core::{BindingId, FieldLabel};
use crate::source::Span;

#[derive(Clone)]
pub(in crate::types::fields::settlement) struct RefusedRead {
    label: FieldLabel,
    owner: BindingId,
    refused_at: Span,
}

impl RefusedRead {
    pub(in crate::types::fields::settlement) fn at_label(
        label: &FieldLabel,
        owner: BindingId,
    ) -> Self {
        Self::at_call(label, owner, label.span)
    }

    pub(in crate::types::fields::settlement) fn at_call(
        label: &FieldLabel,
        owner: BindingId,
        call: Span,
    ) -> Self {
        Self {
            label: label.clone(),
            owner,
            refused_at: call,
        }
    }

    pub(in crate::types::fields::settlement) fn label(&self) -> &FieldLabel {
        &self.label
    }

    pub(in crate::types::fields::settlement) fn place(&self) -> (Span, BindingId) {
        (self.refused_at, self.owner)
    }

    pub(in crate::types::fields::settlement) fn repeats(&self, other: &Self) -> bool {
        self.place() == other.place() && self.read() == other.read()
    }

    fn read(&self) -> (Span, &str) {
        (self.label.span, &self.label.name)
    }
}
