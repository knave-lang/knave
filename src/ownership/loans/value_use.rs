use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct ValueUse {
    pub binding: BindingId,
    pub span: Span,
    form: UseForm,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UseForm {
    Named,
    PassedOn,
}

impl ValueUse {
    pub fn named(binding: BindingId, span: Span) -> Self {
        Self {
            binding,
            span,
            form: UseForm::Named,
        }
    }

    pub fn names(&self, binding: BindingId) -> bool {
        self.binding == binding && self.form == UseForm::Named
    }

    pub fn passed_on(binding: BindingId, span: Span) -> Self {
        Self {
            binding,
            span,
            form: UseForm::PassedOn,
        }
    }
}
