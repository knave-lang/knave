use super::stored_arguments::Store;
use crate::core::BindingId;
use crate::types::TypedProgram;

pub(super) trait ParameterTies {
    fn program(&self) -> &TypedProgram;
    fn know(&self, function: BindingId) -> bool;
    fn may_return(&self, function: BindingId, position: usize) -> bool;
    fn lends_content_alone(&self, function: BindingId, position: usize) -> bool;
    fn stores_of(&self, function: BindingId) -> Vec<Store>;
}
