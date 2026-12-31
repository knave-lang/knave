use crate::core::BindingId;

#[derive(Clone, Copy)]
pub(in crate::types) struct VariantArmReference {
    pub(in crate::types) outer: Option<BindingId>,
    pub(in crate::types) variant: BindingId,
}
