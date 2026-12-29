use crate::core::{BindingId, ImplAssociatedType, ImplMethod, ModuleId, TypeExpr};

#[derive(Clone, Copy)]
pub(in crate::types) struct ImplItem<'a> {
    pub(in crate::types) module: ModuleId,
    pub(in crate::types) trait_binding: BindingId,
    pub(in crate::types) implementor: &'a TypeExpr,
    pub(in crate::types) associated: &'a [ImplAssociatedType],
    pub(in crate::types) methods: &'a [ImplMethod],
}
