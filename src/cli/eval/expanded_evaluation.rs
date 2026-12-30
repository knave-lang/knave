use super::expanded_forms::ExpandedForms;
use super::shown_warnings::ShownWarnings;
use crate::check::ProgramChecker;
use crate::cli::exit_status::ExitStatus;
use crate::cli::terminal::Terminal;
use crate::diagnostic::Diagnostics;
use crate::expand::{GeneratedEntry, Program};
use crate::ownership::EnforcedOwnership;
use crate::source::SourceId;
use crate::types::{FormResult, TypedProgram};

pub struct ExpandedEvaluation {
    program: Program,
    module_warnings: Diagnostics,
    forms: ExpandedForms,
}

pub struct CheckedEvaluation {
    pub program: TypedProgram,
    pub printed_forms: Vec<usize>,
}

impl ExpandedEvaluation {
    pub fn new(program: Program, module_warnings: Diagnostics, forms: ExpandedForms) -> Self {
        Self {
            program,
            module_warnings,
            forms,
        }
    }

    pub fn definition_notes(&self) -> Diagnostics {
        self.forms.definition_notes()
    }

    pub fn entry(&self, terminal: &Terminal) -> Result<Option<GeneratedEntry>, ExitStatus> {
        self.forms
            .entry()
            .transpose()
            .map_err(|diagnostics| terminal.source_report().report(&diagnostics))
    }

    pub fn shown_warnings(&self, enclosing: Option<SourceId>) -> ShownWarnings {
        ShownWarnings::new(self.forms.source(), enclosing, &self.module_warnings)
    }

    pub fn checked_with_printing(
        self,
        terminal: &mut Terminal,
        entry: &GeneratedEntry,
        shown: &ShownWarnings,
    ) -> Result<CheckedEvaluation, ExitStatus> {
        let printer = self.forms.printer();
        let mut program = self.program;
        program.enter(entry);
        program.check_also(printer.bound_holder());
        let results = ProgramChecker::form_results(&program, printer.bound_holder())
            .map_err(|diagnostics| terminal.source_report().report(&diagnostics))?;
        terminal
            .source_report()
            .print(&Self::result_notes(&results))
            .passed()?;
        let printed = Self::printed(&results);
        program.enter(&entry.printing(printer, &printed));
        Ok(CheckedEvaluation {
            program: terminal
                .checking()
                .check_showing::<EnforcedOwnership>(&program, |warning| shown.shows(warning))?,
            printed_forms: self.forms.numbers_at(&printed),
        })
    }

    fn result_notes(results: &[FormResult]) -> Diagnostics {
        let mut notes = Diagnostics::default();
        for result in results {
            if let FormResult::Unprintable(note) = result {
                notes.push(note.clone());
            }
        }
        notes
    }

    fn printed(results: &[FormResult]) -> Vec<usize> {
        results
            .iter()
            .enumerate()
            .filter(|(_, result)| matches!(result, FormResult::Printable))
            .map(|(position, _)| position)
            .collect()
    }
}
