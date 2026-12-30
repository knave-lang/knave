use super::set_aside_notes::SetAsideNotes;
use crate::diagnostic::Diagnostics;

pub struct ModuleReport {
    notes: SetAsideNotes,
    warnings: Diagnostics,
}

impl ModuleReport {
    pub fn new(notes: SetAsideNotes, warnings: Diagnostics) -> Self {
        Self { notes, warnings }
    }

    pub fn notes_beside(&self, errors: &Diagnostics) -> Diagnostics {
        let mut notes = self.notes.beside(errors);
        notes.retain(|shown| !shown.severity().is_error());
        notes.extend(self.warnings.clone());
        notes
    }

    pub fn errors_with(&self, errors: Diagnostics) -> Diagnostics {
        let mut every_error = self.notes.beside(&errors);
        every_error.retain(|shown| shown.severity().is_error());
        every_error.extend(errors);
        every_error
    }
}
