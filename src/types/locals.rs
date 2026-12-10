use rustc_hash::FxHashMap;

use super::ty::Type;
use super::variant_arm_reference::VariantArmReference;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct Locals {
    types: FxHashMap<BindingId, Type>,
    variant_arms: FxHashMap<BindingId, VariantArmReference>,
}

impl Locals {
    pub(super) fn bind(&mut self, binding: BindingId, ty: Type) {
        self.types.insert(binding, ty);
    }

    pub(super) fn type_of(&self, binding: BindingId) -> Type {
        self.types[&binding].clone()
    }

    pub(super) fn mark_variant_arm(&mut self, binding: BindingId, reference: VariantArmReference) {
        self.variant_arms.insert(binding, reference);
    }

    pub(super) fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
        self.variant_arms.get(&binding).copied()
    }

    pub(super) fn clear(&mut self) {
        self.types.clear();
        self.variant_arms.clear();
    }
}
