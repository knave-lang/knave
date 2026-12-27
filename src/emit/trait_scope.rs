use std::collections::BTreeSet;

use super::declared_traits::DeclaredTraits;
use crate::core::{BindingId, ModuleId};

pub struct TraitScope<'s> {
    module: ModuleId,
    used: &'s BTreeSet<BindingId>,
    declared: &'s DeclaredTraits<'s>,
}

impl<'s> TraitScope<'s> {
    pub(super) fn new(
        module: ModuleId,
        used: &'s BTreeSet<BindingId>,
        declared: &'s DeclaredTraits<'s>,
    ) -> Self {
        Self {
            module,
            used,
            declared,
        }
    }

    pub(super) fn imported(&self) -> impl Iterator<Item = BindingId> + '_ {
        (self.used.iter().copied()).filter(|used| !self.declared.is_defined_in(*used, self.module))
    }

    pub(super) fn includes(&self, trait_binding: BindingId) -> bool {
        self.used.contains(&trait_binding)
            || self.declared.is_defined_in(trait_binding, self.module)
    }

    pub(super) fn has_the_method_in_another_trait(
        &self,
        rust_name: &str,
        trait_binding: BindingId,
    ) -> bool {
        (self.declared.with_receiver_method(rust_name).iter())
            .any(|candidate| *candidate != trait_binding && self.includes(*candidate))
    }
}
