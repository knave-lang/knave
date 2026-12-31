use super::problems::OwnershipProblems;
use super::stored_definitions::StoredDefinitions;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label, Suggestion};
use crate::source::Span;
use crate::types::{CopyRules, Pipelines, Type, TypedExpr, TypedProgram};

pub struct MovedDefinitionProblems<'a> {
    stored: &'a StoredDefinitions,
    copy: CopyRules<'a>,
    pipelines: Pipelines<'a>,
    bindings: &'a BindingArena,
}

impl<'a> MovedDefinitionProblems<'a> {
    pub fn new(program: &'a TypedProgram, stored: &'a StoredDefinitions) -> Self {
        Self {
            stored,
            copy: CopyRules::new(&program.declarations, &program.generics),
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            bindings: &program.bindings,
        }
    }

    pub fn moved(&self, definition: BindingId, value: &TypedExpr) -> Option<Diagnostic> {
        self.moves_stored_value(definition, &value.ty)
            .then(|| self.stored_value_moved(definition, value))
    }

    fn moves_stored_value(&self, definition: BindingId, value_type: &Type) -> bool {
        self.stored.contains(definition)
            && !self.copy.is_copy(value_type)
            && !matches!(value_type, Type::Function(..))
    }

    fn stored_value_moved(&self, definition: BindingId, value: &TypedExpr) -> Diagnostic {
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
