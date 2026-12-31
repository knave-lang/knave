use rustc_hash::{FxHashMap, FxHashSet};

use super::copied_out::FunctionCopy;
use super::ty::Type;
use super::variant_arm_reference::VariantArmReference;
use super::written_parameters::WrittenExtent;
use crate::core::BindingId;

mod local_types;
mod written_types;
pub(super) use local_types::LocalTypes;
use written_types::WrittenTypes;

#[derive(Default)]
pub(super) struct Locals {
    types: LocalTypes,
    variant_arms: FxHashMap<BindingId, VariantArmReference>,
    declared_as_function: FxHashSet<BindingId>,
    written_types: WrittenTypes,
}

impl Locals {
    pub(super) fn bind(&mut self, binding: BindingId, ty: Type, extent: WrittenExtent) {
        self.types.bind(binding, ty);
        self.written_types.record(binding, extent);
    }

    pub(super) fn types(&self) -> &LocalTypes {
        &self.types
    }

    pub(super) fn mark_variant_arm(&mut self, binding: BindingId, reference: VariantArmReference) {
        self.variant_arms.insert(binding, reference);
    }

    pub(super) fn written_types(&self) -> &WrittenTypes {
        &self.written_types
    }

    pub(super) fn mark_declared_as_function(&mut self, binding: BindingId) {
        self.declared_as_function.insert(binding);
    }

    pub(super) fn copies_function(&self, binding: BindingId) -> bool {
        self.declared_as_function.contains(&binding)
            && FunctionCopy::borrows_function(self.types.of(binding))
    }

    pub(super) fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
        self.variant_arms.get(&binding).copied()
    }
}
