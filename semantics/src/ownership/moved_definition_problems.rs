use super::problems::OwnershipProblems;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label, Suggestion};
use crate::source::Span;
use crate::types::{Pipelines, TypedExpr};

pub struct MovedDefinitionProblems<'a> {
    pipelines: Pipelines<'a>,
    bindings: &'a BindingArena,
}

impl<'a> MovedDefinitionProblems<'a> {
    pub fn new(pipelines: Pipelines<'a>, bindings: &'a BindingArena) -> Self {
        Self {
            pipelines,
            bindings,
        }
    }

    pub fn moved(&self, definition: BindingId, value: &TypedExpr) -> Diagnostic {
        let name = self.bindings.get(definition).name();
        let moved = Self::definition_move(name, value.span);
        if self.pipelines.is_pipeline(&value.ty) {
            return Self::collect_help(moved, name);
        }
        Self::clone_help(moved, name, value.span)
    }

    fn definition_move(name: &str, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::NEEDS_OWNERSHIP,
            format!("cannot move `{name}` out of a top-level definition"),
            Label::new(span, "a top-level definition can only be borrowed"),
        )
    }

    fn collect_help(moved: Diagnostic, name: &str) -> Diagnostic {
        OwnershipProblems::lazy_pipeline_note(moved, &format!("`{name}`")).with_help(format!(
            "collect it where it is defined, as in `(def {name} (collect ...))`, or write a function that rebuilds it"
        ))
    }

    fn clone_help(moved: Diagnostic, name: &str, span: Span) -> Diagnostic {
        moved.with_suggestion(
            "clone the value to own a copy",
            Suggestion::new(span, format!("(clone {name})")),
        )
    }
}
