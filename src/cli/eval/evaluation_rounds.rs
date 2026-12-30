use rustc_hash::FxHashSet;

use super::broken_form::BrokenForm;
use super::evaluation_inputs::EvaluationInputs;
use super::evaluation_round::EvaluationRound;
use super::expanded_evaluation::ExpandedEvaluation;
use super::expanded_forms::ExpandedForms;
use super::round_errors::RoundErrors;
use super::set_aside_notes::SetAsideNotes;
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
    notes: SetAsideNotes,
}

type Round = EvaluationRound<ExpandedForms>;

struct CheckedModule {
    program: Program,
    warnings: Diagnostics,
}

impl<'a> EvaluationRounds<'a> {
    pub fn new(inputs: EvaluationInputs<'a>, request: EvaluationRequest) -> Self {
        Self {
            inputs,
            request,
            notes: SetAsideNotes::default(),
        }
    }

    pub fn settle(mut self, terminal: &mut Terminal) -> Result<ExpandedEvaluation, ExitStatus> {
        loop {
            let (program, round) = self.expand(terminal)?;
            match self.settled(program, &round, terminal) {
                Ok(Some(evaluation)) => {
                    self.report_module(terminal, &evaluation.warnings)?;
                    let CheckedModule { program, warnings } = evaluation;
                    return Ok(ExpandedEvaluation::new(program, warnings, round.forms));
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
                return self.set_aside_mistyped(round, errors);
            }
        };
        let warnings = typed.warnings;
        if let Err(diagnostics) = self.leveled(terminal, &warnings) {
            let errors = self.located(terminal, round, &diagnostics);
            return self.set_aside_round(round, errors);
        }
        Ok(Some(CheckedModule { program, warnings }))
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

    fn leveled(&self, terminal: &Terminal, warnings: &Diagnostics) -> Result<(), Diagnostics> {
        if !self.inputs.module.is_reported() {
            return Ok(());
        }
        let leveled = terminal.source_report().leveled(warnings);
        leveled.into_result(())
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

    fn set_aside_mistyped(
        &mut self,
        round: &Round,
        errors: RoundErrors,
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        if !self.notes.hold_an_import() {
            return self.set_aside_round(round, errors);
        }
        if !errors.entered.is_empty() {
            let mut refusal = errors.entered;
            refusal.extend(self.notes.all());
            return Err(refusal);
        }
        self.set_aside_without_notes(round, &errors.broken)
    }

    fn set_aside_without_notes(
        &mut self,
        round: &Round,
        mistyped: &[BrokenForm],
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        let mistyped = mistyped.iter().map(|broken| ReachNode::Form(broken.form()));
        let mistyped: Vec<ReachNode> = mistyped.collect();
        let reached = self.reached(round);
        if mistyped.iter().any(|form| reached.contains(form)) {
            return Err(self.notes.refusal_by_imports());
        }
        let reaching = round.survey.reach().forms_reaching(mistyped);
        self.request.set_aside.extend(reaching);
        Ok(None)
    }

    fn report_module(
        &mut self,
        terminal: &Terminal,
        warnings: &Diagnostics,
    ) -> Result<(), ExitStatus> {
        let mut report = std::mem::take(&mut self.notes).all();
        if self.inputs.module.is_reported() {
            report.extend(warnings.clone());
        }
        terminal.source_report().print(&report).passed()
    }

    fn located(
        &self,
        terminal: &Terminal,
        round: &Round,
        diagnostics: &Diagnostics,
    ) -> RoundErrors {
        let leveled = terminal.source_report().leveled(diagnostics);
        RoundErrors::located(&leveled, &self.locator(round), |source| {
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
        refusal.extend(refusing);
        refusal.extend(self.notes.all());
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
        self.notes.add(broken, survey);
        let set_aside = &mut self.request.set_aside;
        set_aside.extend(broken.iter().map(BrokenForm::form));
        let nodes = broken.iter().map(|broken| broken.reach_node(survey));
        set_aside.extend(survey.reach().forms_reaching(nodes.collect()));
    }
}
