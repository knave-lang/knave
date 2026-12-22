use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::caller_types::CallerTypes;
use super::function_uses::{FunctionUses, UseTypes};
use super::ty::{GenericId, Type};
use crate::core::BindingId;

pub(super) struct UseAgreement<'c> {
    callers: &'c CallerTypes,
    agreed: FxHashMap<GenericId, Type>,
    disputed: FxHashSet<GenericId>,
}

impl<'c> UseAgreement<'c> {
    pub(super) fn of(
        group: &[(BindingId, &FunctionUses)],
        callers: &'c CallerTypes,
    ) -> FxHashMap<GenericId, Type> {
        if group.iter().any(|(_, entry)| entry.written) {
            return FxHashMap::default();
        }
        let mut agreement = Self {
            callers,
            agreed: FxHashMap::default(),
            disputed: FxHashSet::default(),
        };
        agreement.count(group);
        agreement.settled(group)
    }

    fn count(&mut self, group: &[(BindingId, &FunctionUses)]) {
        let holds_literal = group.iter().any(|(_, entry)| !entry.literal.is_empty());
        for (_, entry) in group {
            for used in entry.traced_uses() {
                self.count_use(entry, used);
                if !holds_literal && !self.disputed.is_empty() {
                    return;
                }
            }
        }
    }

    fn count_use(&mut self, entry: &FunctionUses, used: &UseTypes) {
        for (param, ty) in entry.params.iter().zip(&used.types) {
            match ty {
                Some(ty) if used.matched && ty.is_concrete() => self.count_type(*param, ty),
                Some(ty) if entry.is_literal(*param) && self.callers.is_uncalled_literal(ty) => {}
                _ => {
                    self.disputed.insert(*param);
                }
            }
        }
    }

    fn count_type(&mut self, param: GenericId, ty: &Type) {
        match self.agreed.entry(param) {
            Entry::Occupied(known) => {
                if known.get() != ty {
                    self.disputed.insert(param);
                }
            }
            Entry::Vacant(open) => {
                open.insert(ty.clone());
            }
        }
    }

    fn settled(mut self, group: &[(BindingId, &FunctionUses)]) -> FxHashMap<GenericId, Type> {
        let disputed = self.disputed;
        self.agreed.retain(|param, _| !disputed.contains(param));
        let agrees_whole = (group.iter().flat_map(|(_, entry)| &entry.params))
            .all(|param| self.agreed.contains_key(param));
        if !agrees_whole {
            self.agreed
                .retain(|param, _| group.iter().any(|(_, entry)| entry.is_literal(*param)));
        }
        self.agreed
    }
}
