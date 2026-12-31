use crate::core::{BindingId, EnumDefiner, EnumRust, TypeBinder, VariantDeclaration};

#[derive(Clone, Copy)]
pub(in crate::types) struct EnumItem<'a> {
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) binders: &'a [TypeBinder],
    pub(in crate::types) variants: &'a [VariantDeclaration],
    pub(in crate::types) rust: &'a Option<EnumRust>,
    pub(in crate::types) definer: &'a Option<EnumDefiner>,
}
