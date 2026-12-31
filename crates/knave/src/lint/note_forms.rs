use super::spanned_forms::SpannedForms;
use crate::core::CoreModule;
use crate::reader::Form;
use crate::source::Span;

pub struct NoteForms;

impl NoteForms {
    pub fn of(module: &CoreModule, span: Span) -> Vec<Form> {
        let notes = module.lint_facts.notes().iter();
        notes
            .map(|(key, notes)| Self::keyed(key, notes, span))
            .collect()
    }

    fn keyed(key: &str, notes: &[Form], span: Span) -> Form {
        let mut parts = vec![SpannedForms::symbol(key, span)];
        parts.extend(notes.iter().cloned());
        SpannedForms::list(parts, span)
    }
}
