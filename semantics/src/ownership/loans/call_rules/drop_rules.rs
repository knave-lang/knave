use super::argument_stores::{ArgumentStore, ArgumentStores};
use super::call_arguments::CallArguments;
use super::template_arguments::TemplateArguments;
use super::template_places::TemplatePlaces;
use super::template_stores::TemplateStores;
use crate::core::BindingId;
use crate::ownership::loans::scopes::owner_notes::OwnerNotes;
use crate::types::{DefinitionTable, PassedCall, TypedExpr, TypedLambda, TypedMatch, TypedProgram};

pub struct DropRules<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    template_arguments: TemplateArguments,
    template_stores: TemplateStores,
}

impl<'p> DropRules<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            template_arguments: TemplateArguments::default(),
            template_stores: TemplateStores::default(),
        }
    }

    pub fn stores_of(&self, call: PassedCall<'_>) -> Vec<ArgumentStore> {
        ArgumentStores::new(self.program, &self.definitions, &self.template_stores).of_call(call)
    }

    pub fn called_function(&self, callee: &TypedExpr) -> Option<(BindingId, &TypedLambda)> {
        let (definition, lambda) = self.definitions.called_definition(callee)?.with_lambda()?;
        Some((definition.binding, lambda))
    }

    pub fn places(&self) -> TemplatePlaces<'_> {
        TemplatePlaces::new(&self.definitions)
    }

    pub fn binds_apart(&self, matched: &TypedMatch) -> bool {
        matched.sole_sure_arm(self.program).is_some()
    }

    pub fn notes(&self) -> OwnerNotes<'_> {
        OwnerNotes::new(self.program, self.calls())
    }

    pub fn calls(&self) -> CallArguments<'_> {
        CallArguments::new(self.program, &self.definitions, &self.template_arguments)
    }
}
