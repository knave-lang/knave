use super::evaluation_output::EvaluationOutput;
use super::evaluation_request::EvaluationRequest;
use super::exit_status::ExitStatus;
use super::forms_text::FormsText;
use super::shown_warnings::ShownWarnings;
use super::terminal::Terminal;
use crate::check::ProgramChecker;
use crate::diagnostic::Diagnostics;
use crate::expand::{ExpandProblems, ExpansionSession, GeneratedEntry, Program, ResultPrinter};
use crate::ownership::EnforcedOwnership;
use crate::reader::Form;
use crate::source::{SourceId, Span};
use crate::types::{FormResult, TypedProgram};

pub struct ExpandedEvaluation {
    program: Program,
    forms_source: SourceId,
    entry: Option<Result<GeneratedEntry, Diagnostics>>,
    definitions: Vec<Span>,
    printer: ResultPrinter,
    form_numbers: Vec<usize>,
}

pub struct CheckedEvaluation {
    pub program: TypedProgram,
    pub printed_forms: Vec<usize>,
}

impl ExpandedEvaluation {
    pub fn new(
        mut session: ExpansionSession<'_>,
        request: &EvaluationRequest,
        text: &FormsText,
        output: &dyn EvaluationOutput,
    ) -> Result<Self, Diagnostics> {
        let forms_source = text.add_to_session(&mut session, request.module.anchor());
        let forms = session.read(forms_source)?;
        let definitions = Self::definitions(&session, request);
        let (form_numbers, running): (Vec<usize>, Vec<Form>) = (1..)
            .zip(forms)
            .filter(|(_, form)| !Self::is_definition(&definitions, form))
            .unzip();
        let entry = Self::generated_entry(&mut session, &running);
        let printer = output.printer(&mut session)?;
        Ok(Self {
            program: session.finish()?,
            forms_source,
            entry,
            definitions,
            printer,
            form_numbers,
        })
    }

    fn definitions(session: &ExpansionSession<'_>, request: &EvaluationRequest) -> Vec<Span> {
        request
            .evaluated
            .iter()
            .copied()
            .filter(|span| session.defines(*span))
            .collect()
    }

    fn is_definition(definitions: &[Span], form: &Form) -> bool {
        definitions
            .iter()
            .any(|definition| definition.range() == form.span().range())
    }

    fn generated_entry(
        session: &mut ExpansionSession<'_>,
        running: &[Form],
    ) -> Option<Result<GeneratedEntry, Diagnostics>> {
        let span = Self::span_of(running)?;
        Some(session.generated_entry(running, span))
    }

    fn span_of(forms: &[Form]) -> Option<Span> {
        let first = forms.first()?.span();
        let last = forms.last()?.span();
        Some(Span::new(
            first.source(),
            first.range().start..last.range().end,
        ))
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn shown_warnings(
        &self,
        enclosing: Option<SourceId>,
        module_warnings: Diagnostics,
    ) -> ShownWarnings {
        ShownWarnings::new(self.forms_source, enclosing, module_warnings)
    }

    pub fn definition_notes(&self) -> Diagnostics {
        let mut notes = Diagnostics::default();
        for span in &self.definitions {
            notes.push(ExpandProblems::evaluated_definition(*span));
        }
        notes
    }

    pub fn entry(&self, terminal: &Terminal) -> Result<Option<GeneratedEntry>, ExitStatus> {
        self.entry
            .clone()
            .transpose()
            .map_err(|diagnostics| terminal.source_report().report(&diagnostics))
    }

    pub fn checked_with_printing(
        self,
        terminal: &mut Terminal,
        entry: &GeneratedEntry,
        shown: &ShownWarnings,
    ) -> Result<CheckedEvaluation, ExitStatus> {
        let mut program = self.program;
        program.enter(entry);
        program.check_also(self.printer.bound_holder());
        let results = ProgramChecker::form_results(&program, self.printer.bound_holder())
            .map_err(|diagnostics| terminal.source_report().report(&diagnostics))?;
        terminal
            .source_report()
            .print(&Self::result_notes(&results))
            .passed()?;
        let printed = Self::printed(&results);
        program.enter(&entry.printing(&self.printer, &printed));
        let printed_forms = printed
            .iter()
            .map(|position| self.form_numbers[*position])
            .collect();
        Ok(CheckedEvaluation {
            program: terminal
                .checking()
                .check_showing::<EnforcedOwnership>(&program, |warning| shown.shows(warning))?,
            printed_forms,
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
