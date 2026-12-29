use crate::types::{DefinitionTable, PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf};

pub struct CoercedArgument<'e> {
    pub position: usize,
    pub value: &'e TypedExpr,
    pub layers: usize,
}

pub struct CoercedArguments<'p> {
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> CoercedArguments<'p> {
    pub fn new(definitions: &'p DefinitionTable<'p>) -> Self {
        Self { definitions }
    }

    pub fn taken_by<'e>(&self, call: PassedCall<'e>) -> Vec<CoercedArgument<'e>> {
        (call.arguments.iter().enumerate())
            .map(|(position, argument)| (position, Self::folded(&argument.value)))
            .filter(|(_, value)| matches!(value.kind, TypedExprKind::Control(_)))
            .filter_map(|(position, value)| {
                let parameter = self.coerced_parameter(call.callee, position)?;
                let kept = parameter.depth_of_references_and_muts()
                    + usize::from(parameter.is_held_as_view());
                (kept > 0).then_some(CoercedArgument {
                    position,
                    value,
                    layers: kept,
                })
            })
            .collect()
    }

    fn folded(value: &TypedExpr) -> &TypedExpr {
        match &value.kind {
            TypedExprKind::Deref(reference) => match &reference.kind {
                TypedExprKind::Borrow(_, lent) => Self::folded(lent),
                _ => value,
            },
            _ => value,
        }
    }

    fn coerced_parameter<'e>(&'e self, callee: &'e TypedExpr, position: usize) -> Option<&'e Type> {
        let function = match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => &callee.ty,
            _ => {
                let definition = self.definitions.called_definition(callee)?;
                definition.with_lambda()?;
                &definition.scheme.body
            }
        };
        (function.parameters()?.get(position))
            .filter(|parameter| !matches!(parameter.innermost_referent(), Type::Generic(_)))
    }
}
