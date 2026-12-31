use super::evaluation_inputs::EvaluationInputs;
use crate::cli::evaluation_request::EvaluationRequest;
use crate::diagnostic::Diagnostics;
use crate::expand::{ExpandProblems, ExpansionSession, GeneratedEntry, ResultPrinter};
use crate::reader::Form;
use crate::source::{SourceId, Span};

pub struct ExpandedForms {
    forms_source: SourceId,
    entry: Option<Result<GeneratedEntry, Diagnostics>>,
    definitions: Vec<Span>,
    printer: ResultPrinter,
    form_numbers: Vec<usize>,
}

impl ExpandedForms {
    pub fn new(
        session: &mut ExpansionSession<'_>,
        request: &EvaluationRequest,
        inputs: &EvaluationInputs<'_>,
    ) -> Result<Self, Diagnostics> {
        let forms_source = inputs
            .forms
            .add_to_session(session, request.module.anchor());
        let forms = session.read(forms_source)?;
        let definitions = Self::definitions(session, request);
        let (form_numbers, running): (Vec<usize>, Vec<Form>) = (1..)
            .zip(forms)
            .filter(|(_, form)| !Self::is_definition(&definitions, form))
            .unzip();
        let entry = Self::generated_entry(session, &running);
        let printer = inputs.output.printer(session)?;
        Ok(Self {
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

    pub fn source(&self) -> SourceId {
        self.forms_source
    }

    pub fn definition_notes(&self) -> Diagnostics {
        let mut notes = Diagnostics::default();
        for span in &self.definitions {
            notes.push(ExpandProblems::evaluated_definition(*span));
        }
        notes
    }

    pub fn entry(&self) -> Option<Result<GeneratedEntry, Diagnostics>> {
        self.entry.clone()
    }

    pub fn module_definitions(&self) -> &[Span] {
        &self.definitions
    }

    pub fn printer(&self) -> &ResultPrinter {
        &self.printer
    }

    pub fn numbers_at(&self, positions: &[usize]) -> Vec<usize> {
        positions
            .iter()
            .map(|position| self.form_numbers[*position])
            .collect()
    }
}
