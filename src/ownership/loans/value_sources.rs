use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::held_value::HeldValue;
use super::holdings::Holdings;
use crate::core::BindingId;

#[derive(Default)]
pub struct ValueSources {
    sources: FxHashMap<BindingId, BTreeSet<HeldValue>>,
}

impl ValueSources {
    pub fn flow_into(&mut self, binding: BindingId, values: impl Iterator<Item = HeldValue>) {
        self.sources.entry(binding).or_default().extend(values);
    }

    pub fn defines(&self, binding: BindingId) -> bool {
        self.sources.contains_key(&binding)
    }

    pub fn of(&self, binding: BindingId) -> impl Iterator<Item = HeldValue> + '_ {
        self.sources.get(&binding).into_iter().flatten().copied()
    }

    pub fn flows(&self) -> impl Iterator<Item = (BindingId, HeldValue)> + '_ {
        self.sources
            .iter()
            .flat_map(|(binding, sources)| sources.iter().map(move |source| (*binding, *source)))
    }

    pub fn captured(&self, returned: &Holdings) -> BTreeSet<BindingId> {
        self.flows()
            .map(|(_, source)| source)
            .chain(returned.values())
            .map(|value| value.binding())
            .filter(|binding| !self.defines(*binding))
            .collect()
    }
}
