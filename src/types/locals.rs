use rustc_hash::FxHashMap;

use super::copied_out::FunctionCopy;
use super::ty::Type;
use super::variant_arm_reference::VariantArmReference;
use crate::core::BindingId;

mod local_functions;
use local_functions::LocalFunctions;

#[derive(Default)]
pub(super) struct Locals {
    types: FxHashMap<BindingId, Type>,
    variant_arms: FxHashMap<BindingId, VariantArmReference>,
    functions: LocalFunctions,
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

    pub(super) fn functions(&self) -> &LocalFunctions {
        &self.functions
    }

    pub(super) fn functions_mut(&mut self) -> &mut LocalFunctions {
        &mut self.functions
    }

    pub(super) fn copies_function(&self, binding: BindingId) -> bool {
        self.functions.is_borrowed(binding) && FunctionCopy::borrows_function(&self.types[&binding])
    }

    pub(super) fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
        self.variant_arms.get(&binding).copied()
    }
}
