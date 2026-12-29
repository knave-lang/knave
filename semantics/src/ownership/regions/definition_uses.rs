use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::function_uses::{FunctionUseSearch, FunctionUses};
use super::open_functions::OpenFunctions;
use super::region_rules::RegionRules;
use super::sharable_lenders::SharableLenders;
use crate::core::BindingId;
use crate::types::{DefinitionTable, TypedLambda};

pub(super) struct DefinitionUses<'a> {
    rules: &'a dyn RegionRules,
    definitions: &'a DefinitionTable<'a>,
    uses_by_definition: RefCell<FxHashMap<BindingId, Rc<Vec<FunctionUses>>>>,
}

impl<'a> DefinitionUses<'a> {
    pub(super) fn new(rules: &'a dyn RegionRules, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            rules,
            definitions,
            uses_by_definition: RefCell::default(),
        }
    }

    pub(super) fn lambda(&self, definition: BindingId) -> Option<&'a TypedLambda> {
        self.definitions
            .definition(definition)?
            .value
            .lambda_value()
    }

    pub(super) fn of(&self, definition: BindingId, lambda: &TypedLambda) -> Rc<Vec<FunctionUses>> {
        if let Some(uses) = self.uses_by_definition.borrow().get(&definition) {
            return Rc::clone(uses);
        }
        let uses = Rc::new(self.restricted(definition, lambda));
        self.uses_by_definition
            .borrow_mut()
            .insert(definition, Rc::clone(&uses));
        uses
    }

    fn restricted(&self, definition: BindingId, lambda: &TypedLambda) -> Vec<FunctionUses> {
        let program = self.rules.program();
        let functions = OpenFunctions::new(program).parameters(lambda);
        if functions.is_empty() {
            return Vec::new();
        }
        let mut uses = FunctionUseSearch::of(program, lambda, &functions);
        SharableLenders::of(self.rules, definition, lambda).restrict(&mut uses);
        uses
    }
}
