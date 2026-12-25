mod entry;
mod hint;

use crate::core::{BindingId, Namespace};
use crate::diagnostic::Diagnostic;
use crate::expand::ExpandProblems;
use crate::expand::bindings::Bindings;
use crate::expand::module_notes::ModuleNotes;
use crate::modules::ModuleRegistry;
use crate::reader::Symbol;
use crate::source::Span;
use entry::ForeignEntry;
use hint::{ForeignNameHint, ForeignTerm};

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

    pub(super) fn report(
        &self,
        unknown: &Symbol,
        namespace: Namespace,
        span: Span,
    ) -> Option<Diagnostic> {
        let hint = self.hint(unknown, namespace)?;
        let unbound = ExpandProblems::unbound(unknown.name(), namespace, span, None);
        Some(hint.added_to(unbound, span))
    }

    fn hint(&self, unknown: &Symbol, namespace: Namespace) -> Option<ForeignNameHint> {
        let mut terms: Vec<(BindingId, ForeignTerm)> = Vec::new();
        for entry in self.entries_written_as(unknown.name()) {
            let Some(binding) = self.visible_term(&entry, unknown, namespace) else {
                continue;
            };
            match terms.iter_mut().find(|(stated, _)| *stated == binding) {
                Some((_, term)) => term.add_language(entry.language),
                None => terms.push((binding, ForeignTerm::of(entry))),
            }
        }
        let terms = terms.into_iter().map(|(_, term)| term).collect();
        ForeignNameHint::new(unknown.shared_name(), terms)
    }

    fn entries_written_as(&self, written: &str) -> Vec<ForeignEntry> {
        let mut entries: Vec<ForeignEntry> = self
            .entries()
            .filter(|entry| entry.is_written_as(written))
            .collect();
        if entries.iter().any(|entry| entry.is_spelled(written)) {
            entries.retain(|entry| entry.is_spelled(written));
        }
        entries
    }

    fn entries(&self) -> impl Iterator<Item = ForeignEntry> {
        self.modules
            .records()
            .filter_map(|record| self.modules.find(record.path()))
            .flat_map(|module| self.notes.of(module, ForeignEntry::NOTE))
            .filter_map(|note| ForeignEntry::for_unknown_names(&note))
    }

    fn visible_term(
        &self,
        entry: &ForeignEntry,
        unknown: &Symbol,
        namespace: Namespace,
    ) -> Option<BindingId> {
        let stated = entry
            .term_namespaces()
            .iter()
            .find_map(|namespace| self.bindings.resolve(&entry.term, *namespace))?;
        let term_beside_unknown =
            Symbol::with_scopes(entry.term.shared_name(), unknown.scopes().clone());
        let visible = self.bindings.resolve(&term_beside_unknown, namespace)?;
        (visible == stated).then_some(stated)
    }
}
