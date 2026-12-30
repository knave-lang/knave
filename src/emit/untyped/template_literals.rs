use crate::emit::bound_literal::BoundLiteral;
use crate::emit::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use crate::emit::plan::EmitPlan;
use crate::source::Span;
use crate::types::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(in crate::emit) struct TemplateLiterals<'a> {
    program: &'a TypedProgram,
    definitions: CalleeDefinitions<'a>,
}

impl<'a> TemplateLiterals<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            definitions: CalleeDefinitions::new(plan),
        }
    }

    pub(in crate::emit) fn given_to(
        &self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
    ) -> Option<Vec<Span>> {
        let literals = Self::among(arguments)?;
        self.is_emitted_from_a_template(callee).then_some(literals)
    }

    fn among(arguments: &[TypedArgument]) -> Option<Vec<Span>> {
        let mut values = arguments.iter().map(|argument| &argument.value);
        if !arguments.is_empty() && values.clone().all(Self::is_literal) {
            return Some(values.map(|literal| literal.span).collect());
        }
        let first = values.find_map(BoundLiteral::of)?;
        let others = values.filter_map(BoundLiteral::of);
        Some(
            std::iter::once(first)
                .chain(others)
                .map(|literal| literal.span)
                .collect(),
        )
    }

    fn is_emitted_from_a_template(&self, callee: &TypedExpr) -> bool {
        !self.is_a_trait_method(callee)
            && matches!(
                self.definitions.of(callee),
                CalleeDefinition::Template { .. }
            )
    }

    fn is_a_trait_method(&self, callee: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) if methods.get(&binding).is_some())
    }

    fn is_literal(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_)))
    }
}
