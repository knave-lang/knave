use crate::core::{ParsedTemplate, PassedArguments, StoredArguments, TemplateExpression};
use crate::types::{ClauseChoice, OpaqueTypes, PassedCall, TypedProgram};

pub(super) struct TakenArguments<'p> {
    program: &'p TypedProgram,
}

impl<'p> TakenArguments<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn include(&self, call: PassedCall, position: usize) -> bool {
        !self.program.template_borrows.is_template(call.callee)
            || self.are_taken_by_a_template(call, position)
    }

    fn are_taken_by_a_template(&self, call: PassedCall, position: usize) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        let is_opaque = OpaqueTypes::new(rust_types).is_opaque(&call.arguments[position].value.ty);
        ClauseChoice::new(self.program).read_selected_template(call.callee, false, |template| {
            !template.borrows(position)
                && (is_opaque && template.receives(position)
                    || Self::moves_into_a_part(template, position))
        })
    }

    fn moves_into_a_part(template: &ParsedTemplate, position: usize) -> bool {
        (template.operation().expression()).is_ok_and(|expression| {
            matches!(expression, TemplateExpression::Path(_))
                || PassedArguments::of(expression).contains(position)
                || StoredArguments::of(expression).contains(position)
        })
    }
}
