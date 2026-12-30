use super::expanded_forms::ExpandedForms;
use super::module_report::ModuleReport;
use super::shown_warnings::ShownWarnings;
use super::typed_results::TypedResults;
use crate::check::ProgramChecker;
use crate::cli::exit_status::ExitStatus;
use crate::cli::terminal::Terminal;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::ownership::EnforcedOwnership;
use crate::source::SourceId;
use crate::types::TypedProgram;

pub struct ExpandedEvaluation {
    checked: CheckedModule,
    report: ModuleReport,
    forms: ExpandedForms,
}

pub struct CheckedModule {
    pub program: Program,
    pub warnings: Diagnostics,
}

pub struct CheckedEvaluation {
    pub program: TypedProgram,
    pub printed_forms: Vec<usize>,
}

struct FormsCheck {
    result_notes: Diagnostics,
    outcome: Result<Option<CheckedEvaluation>, Diagnostics>,
}

impl FormsCheck {
    fn before_results(outcome: Result<Option<CheckedEvaluation>, Diagnostics>) -> Self {
        Self {
            result_notes: Diagnostics::default(),
            outcome,
        }
    }

    fn errors(&self) -> Diagnostics {
        self.outcome.as_ref().err().cloned().unwrap_or_default()
    }

    fn warnings(&self) -> Diagnostics {
        let checked = self.outcome.as_ref().ok().and_then(Option::as_ref);
        checked
            .map(|checked| checked.program.warnings.clone())
            .unwrap_or_default()
    }
}

impl ExpandedEvaluation {
    pub fn new(checked: CheckedModule, report: ModuleReport, forms: ExpandedForms) -> Self {
        Self {
            checked,
            report,
            forms,
        }
    }

    pub fn checked_with_printing(
        mut self,
        terminal: &mut Terminal,
        enclosing: Option<SourceId>,
    ) -> Result<Option<CheckedEvaluation>, ExitStatus> {
        let shown = ShownWarnings::new(self.forms.source(), enclosing, &self.checked.warnings);
        let check = self.check_forms(terminal, &shown);
        let notes = [
            self.report.notes_beside(&check.errors()),
            self.forms.definition_notes(),
            check.result_notes.clone(),
            check.warnings(),
        ];
        for notes in &notes {
            terminal.source_report().print(notes).passed()?;
        }
        check.outcome.map_err(|refusal| {
            let errors = self.report.errors_with(refusal);
            terminal.source_report().report(&errors)
        })
    }

    fn check_forms(&mut self, terminal: &mut Terminal, shown: &ShownWarnings) -> FormsCheck {
        match self.typed_results() {
            Ok(Some(typed)) => FormsCheck {
                result_notes: typed.notes(),
                outcome: self.check_printing(&typed, terminal, shown).map(Some),
            },
            Ok(None) => FormsCheck::before_results(Ok(None)),
            Err(refusal) => FormsCheck::before_results(Err(refusal)),
        }
    }

    fn typed_results(&mut self) -> Result<Option<TypedResults>, Diagnostics> {
        let Some(entry) = self.forms.entry().transpose()? else {
            return Ok(None);
        };
        let holder = self.forms.printer().bound_holder();
        let program = &mut self.checked.program;
        program.enter(&entry);
        program.check_also(holder);
        let results = ProgramChecker::form_results(program, holder)?;
        Ok(Some(TypedResults::new(entry, results)))
    }

    fn check_printing(
        &mut self,
        typed: &TypedResults,
        terminal: &mut Terminal,
        shown: &ShownWarnings,
    ) -> Result<CheckedEvaluation, Diagnostics> {
        let printed = typed.printed();
        let printing = typed.entry().printing(self.forms.printer(), &printed);
        let program = &mut self.checked.program;
        program.enter(&printing);
        let mut checked = terminal
            .checking()
            .check_unreported::<EnforcedOwnership>(program)?;
        checked.warnings.retain(|warning| shown.shows(warning));
        Ok(CheckedEvaluation {
            program: checked,
            printed_forms: self.forms.numbers_at(&printed),
        })
    }
}
