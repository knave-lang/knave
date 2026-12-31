use rustc_hash::FxHashSet;

use super::broken_form::BrokenForm;
use super::evaluation_inputs::EvaluationInputs;
use super::evaluation_round::EvaluationRound;
use super::expanded_evaluation::{CheckedModule, ExpandedEvaluation};
use super::expanded_forms::ExpandedForms;
use super::round_errors::RoundErrors;
use crate::cli::error_location::{EnteredPlace, InputLocator};
use crate::cli::evaluation_request::EvaluationRequest;
use crate::cli::exit_status::ExitStatus;
use crate::cli::terminal::Terminal;
use crate::diagnostic::Diagnostics;
use crate::expand::{EvaluationSurvey, Program, ReachNode};
use crate::ownership::EnforcedOwnership;
use crate::types::TypedProgram;

pub struct EvaluationRounds<'a> {
    inputs: EvaluationInputs<'a>,
    request: EvaluationRequest,
    notes: Diagnostics,
}

type Round = EvaluationRound<ExpandedForms>;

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
            match self.settled(program, &round, terminal) {
                Ok(Some(checked)) => {
                    let notes = self.module_notes(&checked.warnings);
                    return Ok(ExpandedEvaluation::new(checked, notes, round.forms));
                }
                Ok(None) => {}
                Err(refusal) => return Err(terminal.source_report().report(&refusal)),
            }
        }
    }

    fn settled(
        &mut self,
        program: Result<Program, Diagnostics>,
        round: &Round,
        terminal: &mut Terminal,
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        let program = match program {
            Ok(program) => program,
            Err(diagnostics) => {
                let errors = self.located(terminal, round, &diagnostics);
                return self.set_aside_unexpanded(round, errors);
            }
        };
        let typed = match Self::typed(&program, terminal) {
            Ok(typed) => typed,
            Err(diagnostics) => {
                let errors = self.located(terminal, round, &diagnostics);
                return self.set_aside_round(round, errors);
            }
        };
        Ok(Some(CheckedModule {
            program,
            warnings: typed.warnings,
        }))
    }

    fn expand(
        &self,
        terminal: &mut Terminal,
    ) -> Result<(Result<Program, Diagnostics>, Round), ExitStatus> {
        terminal.expansion().evaluate(&self.request, |session| {
            ExpandedForms::new(session, &self.request, &self.inputs)
        })
    }

    fn typed(program: &Program, terminal: &mut Terminal) -> Result<TypedProgram, Diagnostics> {
        let mut checking = terminal.checking();
        checking.check_unreported::<EnforcedOwnership>(program)
    }

    fn set_aside_unexpanded(
        &mut self,
        round: &Round,
        errors: RoundErrors,
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        match errors.refusal_by_hidden_names(&round.survey) {
            Some(refusal) => Err(refusal),
            None => self.set_aside_round(round, errors),
        }
    }

    fn module_notes(self, warnings: &Diagnostics) -> Diagnostics {
        let mut notes = self.notes;
        if self.inputs.module.is_reported() {
            notes.extend(warnings.clone());
        }
        notes
    }

    fn located(
        &self,
        terminal: &Terminal,
        round: &Round,
        diagnostics: &Diagnostics,
    ) -> RoundErrors {
        RoundErrors::located(diagnostics, &self.locator(round), |source| {
            terminal.source_file(source).name().to_string()
        })
    }

    fn locator(&self, round: &Round) -> InputLocator {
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
        round: &Round,
        errors: RoundErrors,
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        let survey = &round.survey;
        let reached = self.reached(round);
        let (reached, unreached): (Vec<BrokenForm>, Vec<BrokenForm>) = errors
            .broken
            .into_iter()
            .partition(|broken| reached.contains(&broken.reach_node(survey)));
        let refusing = Self::refusing_errors(errors.entered, &reached, &round.forms);
        if refusing.is_empty() {
            self.set_aside(&unreached, survey);
            return Ok(None);
        }
        let mut refusal = errors.warnings;
        refusal.extend(self.notes.clone());
        refusal.extend(refusing);
        refusal.extend(BrokenForm::notes(&unreached, survey));
        Err(refusal)
    }

    fn reached(&self, round: &Round) -> FxHashSet<ReachNode> {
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
        self.notes.extend(BrokenForm::notes(broken, survey));
        let set_aside = &mut self.request.set_aside;
        set_aside.extend(broken.iter().map(BrokenForm::form));
        let nodes = broken.iter().map(|broken| broken.reach_node(survey));
        set_aside.extend(survey.reach().forms_reaching(nodes.collect()));
    }
}
