use super::named_function_problems::NamedFunctionProblems;
use super::pasted_type::PastedType;
use super::problems::TypeProblems;
use super::type_slot::TypeSlot;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) enum OpenSite {
    NamedFunction(BindingId, Span),
    WrittenValue(Span),
    Elsewhere(Span),
}

impl OpenSite {
    pub(super) fn span(self) -> Span {
        match self {
            Self::NamedFunction(_, span) | Self::WrittenValue(span) | Self::Elsewhere(span) => span,
        }
    }

    pub(super) fn of_slot(self, slot: TypeSlot) -> Self {
        match slot {
            TypeSlot::Binder(binder_span) => Self::Elsewhere(binder_span),
            TypeSlot::Value | TypeSlot::WrappedFunction => self,
        }
    }

    pub(super) fn missing_annotation(
        self,
        open_type: &PastedType,
        bindings: &BindingArena,
    ) -> Diagnostic {
        match self {
            Self::NamedFunction(definition, span) => {
                let name = bindings.get(definition).name();
                NamedFunctionProblems::cannot_infer(name, open_type, span)
            }
            Self::WrittenValue(span) => TypeProblems::cannot_infer_value(open_type, span),
            Self::Elsewhere(span) => TypeProblems::cannot_infer(span),
        }
    }
}
