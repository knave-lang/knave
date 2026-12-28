use rustc_hash::{FxHashMap, FxHashSet};

use super::copied_out::FunctionCopy;
use super::ty::Type;
use super::variant_arm_reference::VariantArmReference;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct Locals {
    types: FxHashMap<BindingId, Type>,
    variant_arms: FxHashMap<BindingId, VariantArmReference>,
    function_borrows: FxHashSet<BindingId>,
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

    pub(super) fn mark_function_borrow(&mut self, binding: BindingId) {
        self.function_borrows.insert(binding);
    }

    pub(super) fn copies_function(&self, binding: BindingId) -> bool {
        self.function_borrows.contains(&binding)
            && FunctionCopy::borrows_function(&self.types[&binding])
    }

    pub(super) fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
        self.variant_arms.get(&binding).copied()
    }
}
