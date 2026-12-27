use std::collections::BTreeMap;

use crate::core::BindingId;
use crate::types::function_uses::FunctionUses;
use crate::types::ty::GenericId;

pub(super) struct GenericFunctions {
    by_generic: Vec<(GenericId, BindingId)>,
}

impl GenericFunctions {
    pub(super) fn of(entries: &BTreeMap<BindingId, FunctionUses>) -> Self {
        let mut by_generic: Vec<(GenericId, BindingId)> = (entries.iter())
            .flat_map(|(function, entry)| {
                let params = entry.target().params().iter();
                params.map(|generic| (*generic, *function))
            })
            .collect();
        by_generic.sort_unstable();
        Self { by_generic }
    }

    pub(super) fn sharing(&self, generic: GenericId) -> impl Iterator<Item = BindingId> {
        let start = (self.by_generic).partition_point(|(shared, _)| *shared < generic);
        (self.by_generic[start..].iter())
            .take_while(move |(shared, _)| *shared == generic)
            .map(|(_, function)| *function)
    }
}
