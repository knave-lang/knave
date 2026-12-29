use std::rc::Rc;

use super::callee_visit::CalleeVisit;
use super::definition_stores::DefinitionStores;
use crate::core::BindingId;
use crate::types::{Type, TypedDefinition, TypedProgram};

pub(super) trait RegionRules {
    fn program(&self) -> &TypedProgram;
    fn carries_borrow(&self, ty: &Type) -> bool;
    fn definition(&self, binding: BindingId) -> Option<&TypedDefinition>;
    fn callee_visit(&self, callee: BindingId) -> CalleeVisit;
    fn stores_of(&self, definition: BindingId) -> Rc<DefinitionStores>;
    fn is_parameter_of_a_value(&self, parameter: BindingId) -> bool;
}
