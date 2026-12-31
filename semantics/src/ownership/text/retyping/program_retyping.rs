use std::rc::Rc;

use super::binding_slots::BindingSlots;
use super::declared_signatures::DeclaredSignatures;
use super::expression_retyping::ExpressionRetyping;
use super::generic_texts::GenericTexts;
use super::retyped_bindings::RetypedBindings;
use super::retyping_scope::RetypingScope;
use super::slot_types::SlotTypes;
use crate::ownership::text::slot_listing::SlotListing;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_decision_table::TextDecisionTable;
use crate::ownership::text::text_program::rewritten_functions::RewrittenFunctions;
use crate::ownership::text::text_program::sites::Sites;
use crate::ownership::text::text_types::TextTypes;
use crate::ownership::text::written_bindings::WrittenBindings;
use crate::types::{TypedProgram, UnsizedParameters};

pub struct ProgramRetyping<'t, 'g> {
    table: &'t TextDecisionTable<'g>,
    functions: &'t RewrittenFunctions,
    bindings: BindingSlots,
    sites: Rc<Sites>,
}

impl<'t, 'g> ProgramRetyping<'t, 'g> {
    pub fn new(
        (table, functions): (&'t TextDecisionTable<'g>, &'t RewrittenFunctions),
        listing: &SlotListing,
        sites: Rc<Sites>,
    ) -> Self {
        Self {
            table,
            functions,
            bindings: BindingSlots::of(listing),
            sites,
        }
    }

    pub fn apply(&self, program: &mut TypedProgram) {
        let generics = GenericTexts::declare(program, self.table);
        generics.register_views(program);
        let unsized_parameters = UnsizedParameters::of(program.declarations.types().rust_types());
        let slots = SlotTypes::new((self.table, &generics), &unsized_parameters);
        program
            .declarations
            .settlement()
            .text(|owner, field, ty| slots.decided(&SlotOwner::Field(owner, field.into()), ty));
        let written = WrittenBindings::of(program);
        let mut modules = std::mem::take(&mut program.modules);
        let signatures = DeclaredSignatures::of((&modules, &written), slots);
        let types = TextTypes::new(program);
        let view_functions = (modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| types.writes_a_view(definition))
            .map(|definition| definition.binding)
            .collect();
        let scope = RetypingScope {
            program,
            slots,
            sites: &self.sites,
            written: &written,
            signatures: &signatures,
            view_functions: &view_functions,
        };
        let bindings = RetypedBindings::new(slots, &self.bindings);
        let retyping = ExpressionRetyping::new(scope, bindings);
        (modules.iter_mut())
            .flat_map(|module| &mut module.definitions)
            .filter(|definition| self.functions.include(definition))
            .for_each(|definition| retyping.definition(definition));
        program.modules = modules;
    }
}
