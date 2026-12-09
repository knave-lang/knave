use std::rc::Rc;

use crate::core::{BindingId, ModuleId, TraitAssociatedType, TraitMethod, TypeBound};

#[derive(Clone, Copy)]
pub(in crate::types) struct UserTrait<'a> {
    pub(in crate::types) module: ModuleId,
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) rust_name: &'a Rc<str>,
    pub(in crate::types) self_variable: BindingId,
    pub(in crate::types) supertraits: &'a [TypeBound],
    pub(in crate::types) associated: &'a [TraitAssociatedType],
    pub(in crate::types) methods: &'a [TraitMethod],
}

impl UserTrait<'_> {
    pub(in crate::types) fn takes_argument(&self) -> bool {
        !self.associated.is_empty()
    }
}
