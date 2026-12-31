use crate::diagnostic::Diagnostics;
use crate::expand::GeneratedEntry;
use crate::types::FormResult;

pub struct TypedResults {
    entry: GeneratedEntry,
    results: Vec<FormResult>,
}

impl TypedResults {
    pub fn new(entry: GeneratedEntry, results: Vec<FormResult>) -> Self {
        Self { entry, results }
    }

    pub fn entry(&self) -> &GeneratedEntry {
        &self.entry
    }

    pub fn notes(&self) -> Diagnostics {
        let results = self.results.iter();
        results
            .filter_map(|result| match result {
                FormResult::Unprintable(note) => Some(note.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn printed(&self) -> Vec<usize> {
        let results = self.results.iter().enumerate();
        results
            .filter(|(_, result)| matches!(result, FormResult::Printable))
            .map(|(position, _)| position)
            .collect()
    }
}
