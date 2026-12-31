use super::NamedFunction;
use crate::core::BindingId;
use crate::types::traits::ImplSelection;
use crate::types::ty::Type;

#[derive(Clone, Debug)]
pub struct WrappedFunction {
    pub binding: BindingId,
    pub selected: Option<ImplSelection>,
    pub ty: Type,
}

impl WrappedFunction {
    pub fn named(&self) -> NamedFunction<'_> {
        NamedFunction {
            binding: self.binding,
            selected: self.selected,
            ty: &self.ty,
        }
    }
}
