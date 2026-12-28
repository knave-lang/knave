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
        let (parameters, result) = self.signature_of(call.callee)?;
        let item = self.pipelines.yielded_item(result)?;
        let source = self.only_lender(call.arguments)?;
        if self.pipelines.yielded_item(&parameters[source]) == Some(item) {
            return self.layers_around_the_items_of(&call.arguments[source].value);
        }
        if Self::is_lent_a_container_of(item, &parameters[source]) {
            return Some(CrossedLayers::from(Self::REFERENCE_TO_THE_CONTAINER));
        }
        LifetimeTies::lent_positions(parameters, item)?
            .contains(&source)
            .then(CrossedLayers::default)
    }

    fn signature_of<'t>(&'t self, callee: &'t TypedExpr) -> Option<(&'t [Type], &'t Type)> {
        self.definitions.called_template(callee)?;
        let template = self.definitions.called_definition(callee);
        match template.map_or(&callee.ty, |template| &template.scheme.body) {
            Type::Function(_, parameters, result) => Some((parameters, result)),
            _ => None,
        }
    }

    fn is_lent_a_container_of(item: &Type, parameter: &Type) -> bool {
        matches!(parameter, Type::Ref(_, container) if container.parts() == [item])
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
            _ => {
                matches!(argument.borrow, Borrow::Shared | Borrow::Mutable)
                    || self.program.type_holds_borrow(&value.ty)
            }
        }
    }
}
