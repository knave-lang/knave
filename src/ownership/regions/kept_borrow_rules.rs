use std::rc::Rc;

use super::callee_visit::CalleeVisit;
use super::definition_stores::DefinitionStores;
use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::types::{BorrowingTypes, Type, TypedDefinition, TypedProgram};

pub(super) struct KeptBorrowRules<'r> {
    rules: &'r dyn RegionRules,
}

impl<'r> KeptBorrowRules<'r> {
    pub(super) fn new(rules: &'r dyn RegionRules) -> Self {
        Self { rules }
    }
}

impl RegionRules for KeptBorrowRules<'_> {
    fn program(&self) -> &TypedProgram {
        self.rules.program()
    }

    fn carries_borrow(&self, ty: &Type) -> bool {
        self.rules.carries_borrow(ty) || BorrowingTypes::of(self.program()).keeps_borrow(ty)
    }

    fn definition(&self, binding: BindingId) -> Option<&TypedDefinition> {
        self.rules.definition(binding)
    }

    fn callee_visit(&self, callee: BindingId) -> CalleeVisit {
        self.rules.callee_visit(callee)
    }

    fn stores_of(&self, definition: BindingId) -> Rc<DefinitionStores> {
        self.rules.stores_of(definition)
    }

    fn is_parameter_of_a_value(&self, parameter: BindingId) -> bool {
        self.rules.is_parameter_of_a_value(parameter)
    }
}
