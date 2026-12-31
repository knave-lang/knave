use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::patterns::VariantArmReference;
use crate::types::signatures::WrittenExtent;
use crate::types::ty::Type;
use crate::types::typed::FunctionCopy;

mod written_types;
use written_types::WrittenTypes;

#[derive(Default)]
pub(in crate::types) struct Locals {
    types: FxHashMap<BindingId, Type>,
    variant_arms: FxHashMap<BindingId, VariantArmReference>,
    declared_as_function: FxHashSet<BindingId>,
    written_types: WrittenTypes,
}

impl Locals {
    pub(in crate::types) fn bind(&mut self, binding: BindingId, ty: Type, extent: WrittenExtent) {
        self.types.insert(binding, ty);
        self.written_types.record(binding, extent);
    }

    pub(in crate::types) fn type_of(&self, binding: BindingId) -> Type {
        self.types[&binding].clone()
    }

    pub(in crate::types) fn mark_variant_arm(
        &mut self,
        binding: BindingId,
        reference: VariantArmReference,
    ) {
        self.variant_arms.insert(binding, reference);
    }

    pub(in crate::types) fn written_types(&self) -> &WrittenTypes {
        &self.written_types
    }

    pub(in crate::types) fn mark_declared_as_function(&mut self, binding: BindingId) {
        self.declared_as_function.insert(binding);
    }

    pub(in crate::types) fn copies_function(&self, binding: BindingId) -> bool {
        self.declared_as_function.contains(&binding)
            && FunctionCopy::borrows_function(&self.types[&binding])
    }

    pub(in crate::types) fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
        self.variant_arms.get(&binding).copied()
    }
}
