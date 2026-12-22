use super::{ContainerView, EmittedGenerics, Implementations, TypeShape};
use crate::types::borrowed_index::BorrowedIndex;
use crate::types::clause_choice::ClauseChoice;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct EmittedCalls<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> EmittedCalls<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(super) fn called(&self, callee: &TypedExpr, passed: &[Option<Type>]) -> Type {
        let Some(definition) = self.called_definition(callee) else {
            return Self::called_as_checked(&callee.ty, passed);
        };
        let declared = &definition.scheme.body;
        let mut generics = EmittedGenerics::default();
        let parameters = declared.parameters().unwrap_or_default();
        for (parameter, passed) in parameters.iter().zip(passed) {
            if let Some(passed) = passed {
                generics.pass(parameter, passed);
            }
        }
        generics.settle(declared, &callee.ty);
        generics.fill(declared)
    }

    pub(super) fn indexes_in_place(&self, callee: &TypedExpr) -> bool {
        let template = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(template.clone()),
            _ => self.called_definition(callee).and_then(|definition| {
                let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &definition.value.kind else {
                    return None;
                };
                let choice = ClauseChoice::new(self.program);
                Some(choice.for_call(template, definition, &callee.ty))
            }),
        };
        template.is_some_and(|template| BorrowedIndex::place(&template.template).is_some())
    }

    pub(super) fn fills_a_template(&self, callee: &TypedExpr) -> bool {
        let written = self
            .called_definition(callee)
            .map_or(callee, |definition| &definition.value);
        matches!(written.kind, TypedExprKind::Leaf(TypedLeaf::Rust(_)))
    }

    fn called_definition(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.implementations.definition(*binding)
            }
            _ => None,
        }
    }

    fn called_as_checked(checked: &Type, passed: &[Option<Type>]) -> Type {
        let Type::Function(kind, parameters, result) = checked else {
            return checked.clone();
        };
        let emitted: Vec<Type> = parameters
            .iter()
            .zip(passed)
            .map(|(parameter, passed)| passed.as_ref().unwrap_or(parameter))
            .map(Type::without_written_lifetimes)
            .collect();
        let mut pairs = parameters.iter().zip(&emitted);
        let is_as_checked = pairs.all(|(parameter, emitted)| {
            let parameter = parameter.without_written_lifetimes();
            ContainerView::new(emitted, &parameter).keeps_every_part()
        });
        let result = if is_as_checked {
            result.as_ref().clone()
        } else {
            TypeShape::of(result).without_references()
        };
        Type::Function(*kind, emitted, Box::new(result))
    }
}
