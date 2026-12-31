use super::unsized_argument_problems::UnsizedArgumentProblems;
use crate::core::{BindingArena, BindingId, TypeExpr, TypeExprKind};
use crate::diagnostic::Diagnostic;
use crate::types::declarations::Declarations;
use crate::types::ty::{NameDisplay, Type};

pub(in crate::types) struct UnsizedArguments<'a> {
    bindings: &'a BindingArena,
    declarations: &'a Declarations,
}

impl<'a> UnsizedArguments<'a> {
    pub(in crate::types) fn new(
        bindings: &'a BindingArena,
        declarations: &'a Declarations,
    ) -> Self {
        Self {
            bindings,
            declarations,
        }
    }

    pub(in crate::types) fn check(&self, written: &TypeExpr) -> Result<(), Diagnostic> {
        self.problem_in(written.where_body()).map_or(Ok(()), Err)
    }

    fn problem_in(&self, written: &TypeExpr) -> Option<Diagnostic> {
        self.argument_problem(written).or_else(|| {
            let mut parts = written.parts().into_iter();
            parts.find_map(|part| self.problem_in(part))
        })
    }

    fn argument_problem(&self, written: &TypeExpr) -> Option<Diagnostic> {
        let TypeExprKind::Named(holder, arguments) = written.kind() else {
            return None;
        };
        let arguments = arguments.iter().enumerate();
        arguments
            .filter(|(position, _)| self.needs_size(*holder, *position))
            .find_map(|(_, argument)| self.unsized_problem(*holder, argument))
    }

    fn needs_size(&self, holder: BindingId, position: usize) -> bool {
        let projections = self.declarations.traits().table.projections();
        let rust_types = &self.declarations.types().rust_types;
        !projections.is_projection(holder) && !rust_types.parameter_may_be_unsized(holder, position)
    }

    fn unsized_problem(&self, holder: BindingId, argument: &TypeExpr) -> Option<Diagnostic> {
        let problems =
            || UnsizedArgumentProblems::new(NameDisplay::new(self.bindings).show(holder));
        match argument.kind() {
            TypeExprKind::Primitive(primitive) => Type::Primitive(*primitive)
                .is_held_as_view()
                .then(|| problems().text(argument.span())),
            TypeExprKind::Named(binding, _) => (self.declarations.types().rust_types)
                .is_slice(*binding)
                .then(|| problems().slice(argument.span())),
            _ => None,
        }
    }
}
