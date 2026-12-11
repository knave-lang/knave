use crate::core::BindingId;
use crate::types::ty::Type;

pub(in crate::types) trait TypeArguments {
    fn fresh_arguments(&mut self, owner: BindingId) -> Vec<Type>;
}
