use rustc_hash::FxHashSet;

use super::broken_form::BrokenForm;
use super::error_location::{EnteredPlace, InputLocator};
use super::evaluation_inputs::EvaluationInputs;
use super::evaluation_request::EvaluationRequest;
use super::evaluation_round::EvaluationRound;
use super::exit_status::ExitStatus;
use super::expanded_evaluation::ExpandedEvaluation;
use super::expanded_forms::ExpandedForms;
use super::round_errors::RoundErrors;
use super::terminal::Terminal;
use crate::diagnostic::Diagnostics;
use crate::expand::{EvaluationSurvey, Program, ReachNode};
use crate::ownership::EnforcedOwnership;

pub struct EvaluationRounds<'a> {
    inputs: EvaluationInputs<'a>,
    request: EvaluationRequest,
    notes: Diagnostics,
}

impl<'a> EvaluationRounds<'a> {
    pub fn new(inputs: EvaluationInputs<'a>, request: EvaluationRequest) -> Self {
        Self {
            inputs,
            request,
            notes: Diagnostics::default(),
        }
    }

    pub fn settle(mut self, terminal: &mut Terminal) -> Result<ExpandedEvaluation, ExitStatus> {
        loop {
            let (program, round) = self.expand(terminal)?;
            match self.checked(program, terminal) {
                Ok((program, warnings)) => {
                    self.report_module(terminal, &warnings)?;
                    return Ok(ExpandedEvaluation::new(program, warnings, round.forms));
                }
                Err(diagnostics) => self
                    .set_aside_round(&round, self.located(terminal, &round, &diagnostics))
                    .map_err(|refusal| terminal.source_report().report(&refusal))?,
            }
        }
    }

    fn expand(
        &self,
        terminal: &mut Terminal,
    ) -> Result<(Result<Program, Diagnostics>, EvaluationRound<ExpandedForms>), ExitStatus> {
        terminal.expansion().evaluate(&self.request, |session| {
            ExpandedForms::new(session, &self.request, &self.inputs)
        })
    }

    fn checked(
        &self,
        program: Result<Program, Diagnostics>,
        terminal: &mut Terminal,
    ) -> Result<(Program, Diagnostics), Diagnostics> {
        let program = program?;
        let typed = terminal
            .checking()
            .check_unreported::<EnforcedOwnership>(&program)?;
        if self.inputs.module.is_reported() {
            let leveled = terminal.source_report().leveled(&typed.warnings);
            leveled.into_result(())?;
        }
        Ok((program, typed.warnings))
    }

    fn report_module(
        &mut self,
        terminal: &Terminal,
        warnings: &Diagnostics,
    ) -> Result<(), ExitStatus> {
        let mut report = std::mem::take(&mut self.notes);
        if self.inputs.module.is_reported() {
            report.extend(warnings.clone());
        }
        terminal.source_report().print(&report).passed()
    }

    fn located(
        &self,
        terminal: &Terminal,
        round: &EvaluationRound<ExpandedForms>,
        diagnostics: &Diagnostics,
    ) -> RoundErrors {
        let leveled = terminal.source_report().leveled(diagnostics);
        RoundErrors::located(&leveled, &self.locator(round), |source| {
            terminal.source_file(source).name().to_string()
        })
    }

    fn locator(&self, round: &EvaluationRound<ExpandedForms>) -> InputLocator {
        let entered = EnteredPlace::Forms(self.request.evaluated.clone());
        if !self.inputs.module.is_reported() {
            return InputLocator::new(Vec::new(), entered, Vec::new());
        }
        InputLocator::new(
            round.survey.forms().to_vec(),
            entered,
            round.loaders.clone(),
        )
    }

    fn set_aside_round(
        &mut self,
        round: &EvaluationRound<ExpandedForms>,
        errors: RoundErrors,
    ) -> Result<(), Diagnostics> {
        let survey = &round.survey;
        let reached = self.reached(round);
        let (reached, unreached): (Vec<BrokenForm>, Vec<BrokenForm>) = errors
            .broken
            .into_iter()
            .partition(|broken| reached.contains(&broken.reach_node(survey)));
        let refusing = Self::refusing_errors(errors.entered, &reached, &round.forms);
        if refusing.is_empty() {
            self.set_aside(&unreached, survey);
            return Ok(());
        }
        let mut refusal = errors.warnings;
        refusal.extend(refusing);
        refusal.extend(self.notes.clone());
        refusal.extend(Self::notes(&unreached, survey));
        Err(refusal)
    }

    fn reached(&self, round: &EvaluationRound<ExpandedForms>) -> FxHashSet<ReachNode> {
        let survey = &round.survey;
        let definitions = round.forms.module_definitions().iter();
        let mut evaluated = self.request.evaluated.clone();
        evaluated.extend(definitions.filter_map(|definition| survey.form_holding(*definition)));
        survey.reach().reached_by_evaluation(&evaluated)
    }

    fn refusing_errors(
        entered: Diagnostics,
        reached: &[BrokenForm],
        forms: &ExpandedForms,
    ) -> Diagnostics {
        let mut refusing = entered;
        refusing.extend(
            reached
                .iter()
                .map(|broken| broken.error().clone())
                .collect(),
        );
        if refusing.is_empty() {
            return forms.entry().and_then(Result::err).unwrap_or_default();
        }
        refusing
    }

    fn set_aside(&mut self, broken: &[BrokenForm], survey: &EvaluationSurvey) {
        self.notes.extend(Self::notes(broken, survey));
        let set_aside = &mut self.request.set_aside;
        set_aside.extend(broken.iter().map(BrokenForm::form));
        let nodes = broken.iter().map(|broken| broken.reach_node(survey));
        set_aside.extend(survey.reach().forms_reaching(nodes.collect()));
    }

    fn notes(broken: &[BrokenForm], survey: &EvaluationSurvey) -> Diagnostics {
        broken.iter().map(|broken| broken.note(survey)).collect()
    }
}
