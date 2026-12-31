use super::rule_entry::RuleEntry;
use crate::core::{BindingArena, BindingId, CoreModule};

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct RuleEntries([BindingId; RuleEntry::NAMED.len()]);

impl RuleEntries {
    pub(super) fn exported_by(lint: &CoreModule, bindings: &BindingArena) -> Self {
        Self(RuleEntry::NAMED.map(|(_, name)| {
            lint.exports()
                .binding_named(name, bindings)
                .expect("the lint module exports its entries")
        }))
    }

    pub fn binding(&self, entry: RuleEntry) -> BindingId {
        self.0[entry as usize]
    }

    pub fn bindings(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.0.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::super::SavedPrelude;
    use super::RuleEntry;
    use crate::expand::FixtureRuntime;

    #[test]
    fn each_entry_has_the_binding_at_its_place_among_all_entries() {
        let rules = SavedPrelude::rules(SavedPrelude::build(&FixtureRuntime).leak())
            .expect("the saved lint rules load");
        let entries = rules.entries();
        let named: Vec<_> = RuleEntry::NAMED
            .map(|(entry, _)| entries.binding(entry))
            .to_vec();
        assert_eq!(named, entries.bindings().collect::<Vec<_>>());
    }
}
