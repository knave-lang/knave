use crate::core::BindingId;
use crate::types::definition_table::DefinitionTable;
use crate::types::stated_types::{LocalSource, SoughtNumber, StatedTypes, StatingRules};
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedBinder, TypedDefinition, TypedExpr, TypedLambda, TypedProgram};

pub(in crate::types) struct OwnTypes<'t> {
    stated: StatedTypes<OwnTypeRules<'t>>,
}

impl<'t> OwnTypes<'t> {
    pub(in crate::types) fn new(typed: &'t TypedProgram) -> Self {
        Self {
            stated: StatedTypes::new(OwnTypeRules {
                typed,
                definitions: DefinitionTable::of(typed),
            }),
        }
    }

    pub(super) fn include(&self, value: &TypedExpr, sought: SoughtNumber<'_>) -> bool {
        self.stated.include(value, sought)
    }
}

struct OwnTypeRules<'t> {
    typed: &'t TypedProgram,
    definitions: DefinitionTable<'t>,
}

impl StatingRules for OwnTypeRules<'_> {
    fn program(&self) -> &TypedProgram {
        self.typed
    }

    fn definition(&self, binding: BindingId) -> Option<&TypedDefinition> {
        self.definitions.definition(binding)
    }

    fn number_literal_states_its_type(&self, _: &TypedExpr) -> bool {
        false
    }

    fn literal_that_replaces<'e>(&self, _: &'e TypedExpr) -> Option<&'e TypedExpr> {
        None
    }

    fn writes_type_argument(&self, _: &TypedExpr, _: GenericId) -> bool {
        false
    }

    fn let_states_its_type(&self, binder: &TypedBinder, _: &TypedExpr) -> bool {
        binder.names_its_type
    }

    fn stated_parameter_types<'l>(&self, closure: &'l TypedLambda) -> Vec<Option<&'l Type>> {
        (closure.params.iter())
            .map(|parameter| parameter.names_its_type.then_some(&parameter.ty))
            .collect()
    }

    fn untyped_source(&self, _: BindingId) -> Option<LocalSource<'_>> {
        None
    }
}
