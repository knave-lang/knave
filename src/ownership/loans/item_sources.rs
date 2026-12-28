use super::crossed_layers::CrossedLayers;
use crate::types::{
    Borrow, DefinitionTable, LifetimeTies, PassedCall, Pipelines, Type, TypedArgument, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct ItemSources<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    pipelines: Pipelines<'p>,
}

impl<'p> ItemSources<'p> {
    const REFERENCE_TO_THE_CONTAINER: usize = 1;

    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
        }
    }

    pub fn layers_around_the_items_of(&self, iterator: &TypedExpr) -> Option<CrossedLayers> {
        let call = PassedCall::of(iterator)?;
        self.definitions.called_template(call.callee)?;
        let template = self.definitions.called_definition(call.callee);
        let written = template.map_or(&call.callee.ty, |template| &template.scheme.body);
        let Type::Function(_, parameters, result) = written else {
            return None;
        };
        let item = self.pipelines.yielded_item(result)?;
        let source = self.only_lender(call.arguments)?;
        match &parameters[source] {
            parameter if self.pipelines.yielded_item(parameter) == Some(item) => {
                self.layers_around_the_items_of(&call.arguments[source].value)
            }
            Type::Ref(_, container) if container.parts() == [item] => {
                Some(CrossedLayers::from(Self::REFERENCE_TO_THE_CONTAINER))
            }
            Type::Ref(..) if Self::lends_the_items(parameters, item, source) => {
                Some(CrossedLayers::default())
            }
            _ => None,
        }
    }

    fn lends_the_items(parameters: &[Type], item: &Type, source: usize) -> bool {
        let lends_its_parts = matches!(
            (&parameters[source], item),
            (Type::Ref(_, container), Type::Ref(_, part)) if container.parts() == [&**part]
        );
        lends_its_parts
            || LifetimeTies::lent_positions(parameters, item)
                .is_some_and(|lent| lent.contains(&source))
    }

    fn only_lender(&self, arguments: &[TypedArgument]) -> Option<usize> {
        let mut lenders = (arguments.iter().enumerate())
            .filter(|(_, argument)| self.may_lend(argument))
            .map(|(position, _)| position);
        lenders.next().filter(|_| lenders.next().is_none())
    }

    fn may_lend(&self, argument: &TypedArgument) -> bool {
        let value = &argument.value;
        match &value.kind {
            TypedExprKind::Leaf(leaf) if !matches!(leaf, TypedLeaf::Local(_)) => false,
            _ if matches!(value.ty, Type::Function(..)) => false,
            _ => {
                matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
                    || self.program.type_holds_borrow(&value.ty)
            }
        }
    }
}
