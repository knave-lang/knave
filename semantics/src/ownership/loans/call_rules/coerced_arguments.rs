use crate::ownership::block_calls::TraitMethodCallee;
use crate::ownership::loans::scopes::value_results::ValueResults;
use crate::types::{
    DefinitionTable, PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct CoercedArgument<'e> {
    pub position: usize,
    pub value: &'e TypedExpr,
    pub layers: usize,
}

pub struct CoercedArguments<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> CoercedArguments<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub fn taken_by<'e>(&self, call: PassedCall<'e>) -> Vec<CoercedArgument<'e>> {
        (call.arguments.iter().enumerate())
            .map(|(position, argument)| (position, Self::folded(&argument.value)))
            .filter(|(_, value)| !ValueResults::of(value).is_empty())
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
        let function = if self.is_called_at_its_own_type(callee) {
            &callee.ty
        } else {
            let definition = self.definitions.called_definition(callee)?;
            definition.with_lambda()?;
            &definition.scheme.body
        };
        (function.parameters()?.get(position))
            .filter(|parameter| !matches!(parameter.innermost_referent(), Type::Generic(_)))
    }

    fn is_called_at_its_own_type(&self, callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
            || TraitMethodCallee::method(self.program, callee).is_some()
    }
}
