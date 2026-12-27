mod entry;
mod hint;

use crate::core::{BindingId, Namespace};
use crate::expand::bindings::Bindings;
use crate::expand::module_notes::ModuleNotes;
use crate::modules::ModuleRegistry;
use crate::reader::Symbol;
use entry::{ForeignEntry, Spelling};
pub(super) use hint::ForeignNameHint;
use hint::ForeignTerm;

pub(super) struct ForeignNames<'t> {
    modules: &'t ModuleRegistry,
    notes: &'t ModuleNotes,
    bindings: Bindings<'t>,
}

impl<'t> ForeignNames<'t> {
    pub(super) fn new(
        modules: &'t ModuleRegistry,
        notes: &'t ModuleNotes,
        bindings: Bindings<'t>,
    ) -> Self {
        Self {
            modules,
            notes,
            bindings,
        }
    }

    pub(super) fn terms(&self, unknown: &Symbol, namespace: Namespace) -> Vec<ForeignTerm> {
        let mut terms: Vec<(BindingId, ForeignTerm)> = Vec::new();
        for entry in self.entries_written_as(unknown.name()) {
            let Some(binding) = entry.term_visible_from(unknown, namespace, self.bindings) else {
                continue;
            };
            match terms.iter_mut().find(|(stated, _)| *stated == binding) {
                Some((_, term)) => term.add_language(entry.language()),
                None => terms.push((binding, ForeignTerm::of(&entry))),
            }
        }
        terms.into_iter().map(|(_, term)| term).collect()
    }

    fn entries_written_as(&self, written: &str) -> Vec<ForeignEntry> {
        let spelled: Vec<(Spelling, ForeignEntry)> = self
            .entries()
            .filter_map(|entry| Some((entry.written_as(written)?, entry)))
            .collect();
        let closest = spelled.iter().map(|(spelling, _)| *spelling).min();
        spelled
            .into_iter()
            .filter(|(spelling, _)| Some(*spelling) == closest)
            .map(|(_, entry)| entry)
            .collect()
    }

    fn entries(&self) -> impl Iterator<Item = ForeignEntry> {
        self.modules
            .records()
            .filter_map(|record| self.modules.find(record.path()))
            .flat_map(|module| self.notes.of(module, ForeignEntry::NOTE))
            .filter_map(|note| ForeignEntry::for_unknown_names(&note))
    }
}
