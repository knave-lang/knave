use crate::core::{BindingId, FieldLabel};
use crate::source::Span;

#[derive(Clone)]
pub(super) struct RefusedRead {
    label: FieldLabel,
    owner: BindingId,
    refused_at: Span,
}

impl RefusedRead {
    pub(super) fn at_label(label: &FieldLabel, owner: BindingId) -> Self {
        Self::at_call(label, owner, label.span)
    }

    pub(super) fn at_call(label: &FieldLabel, owner: BindingId, call: Span) -> Self {
        Self {
            label: label.clone(),
            owner,
            refused_at: call,
        }
    }

    pub(super) fn label(&self) -> &FieldLabel {
        &self.label
    }

    pub(super) fn owner(&self) -> BindingId {
        self.owner
    }

    pub(super) fn place(&self) -> (Span, BindingId) {
        (self.refused_at, self.owner)
    }

    pub(super) fn repeats(&self, other: &Self) -> bool {
        let read = |refused: &Self| (refused.label.span, refused.owner);
        read(self) == read(other) && self.label.name == other.label.name
    }
}
