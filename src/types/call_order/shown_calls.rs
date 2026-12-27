use crate::core::{ParsedTemplate, ShownOperation};
use crate::types::clause_choice::ClauseChoice;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedProgram};
use crate::types::unborrowed::Unborrowed;

pub(super) struct ShownCalls<'p> {
    clauses: ClauseChoice<'p>,
}

impl<'p> ShownCalls<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            clauses: ClauseChoice::new(program),
        }
    }

    pub(super) fn may_show(&self, function: &TypedExpr) -> bool {
        let shows_nothing = |template: &ParsedTemplate| {
            !Self::names_a_function(&function.ty, template)
                && ShownOperation::new(&template.operation()).shows_nothing()
        };
        !(Self::takes_only_primitives(&function.ty) && self.template_is(function, shows_nothing))
    }

    fn names_a_function(ty: &Type, template: &ParsedTemplate) -> bool {
        matches!(ty, Type::Function(..)) && template.placeholders().next().is_none()
    }

    pub(super) fn assignment_may_show(&self, template: &TypedExpr) -> bool {
        !self.template_is(template, |template| {
            ShownOperation::new(&template.operation()).only_assigns()
        })
    }

    pub(super) fn may_leave(&self, function: &TypedExpr) -> bool {
        self.template_is(function, |template| template.operation().may_exit_early())
    }

    fn template_is(&self, function: &TypedExpr, holds: impl Fn(&ParsedTemplate) -> bool) -> bool {
        (self.clauses).read_selected_template(function, false, holds)
    }

    fn takes_only_primitives(function: &Type) -> bool {
        (function.parameters().unwrap_or_default().iter())
            .all(|parameter| matches!(Unborrowed::of(parameter), Type::Primitive(_)))
    }
}
