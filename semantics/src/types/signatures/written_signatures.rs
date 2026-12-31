use rustc_hash::FxHashSet;

use crate::core::{BindingId, ItemKind};
use crate::expand::Program;

pub(in crate::types) struct WrittenSignatures(FxHashSet<BindingId>);

impl WrittenSignatures {
    pub(in crate::types) fn of(program: &Program) -> Self {
        let items = (program.modules.iter()).flat_map(|module| &module.items);
        let signed = items.filter_map(|item| match &item.kind {
            ItemKind::Signature(binding, _) => Some(*binding),
            _ => None,
        });
        Self(signed.collect())
    }

    pub(in crate::types) fn contains(&self, binding: BindingId) -> bool {
        self.0.contains(&binding)
    }
}
