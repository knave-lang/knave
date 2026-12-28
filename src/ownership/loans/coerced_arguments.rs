use crate::ownership::call_ties::CoercedValue;
use crate::types::{DefinitionTable, PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf};

pub struct CoercedArguments<'p> {
    definitions: &'p DefinitionTable<'p>,
}

impl<'p> CoercedArguments<'p> {
    pub fn new(definitions: &'p DefinitionTable<'p>) -> Self {
        Self { definitions }
    }

    pub fn taken_by<'e>(&self, call: PassedCall<'e>) -> Vec<CoercedValue<'e>> {
        (call.arguments.iter().enumerate())
            .filter(|(_, argument)| matches!(argument.value.kind, TypedExprKind::Control(_)))
            .filter_map(|(position, argument)| {
                let parameter = self.coerced_parameter(call.callee, position)?;
                let kept = parameter.depth_of_references_and_muts()
                    + usize::from(parameter.is_held_as_view());
                (kept > 0).then_some(CoercedValue {
                    value: &argument.value,
                    layers: kept,
                })
            })
            .collect()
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
