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
use crate::cli::misread_patterns::MisreadPatterns;
use crate::cli::terminal::Terminal;
use crate::diagnostic::Diagnostics;
use crate::expand::{EvaluationSurvey, Program, ReachNode};
use crate::ownership::EnforcedOwnership;
use crate::types::{PatternTypes, TypedProgram};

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
        let mut program = match program {
            Ok(program) => program,
            Err(diagnostics) => return self.set_aside_errors(round, &diagnostics, terminal),
        };
        let typed = match Self::typed(&program, terminal) {
            Ok(typed) => typed,
            Err(diagnostics) => {
                let errors = self.located(terminal, round, &diagnostics);
                return self.set_aside_mistyped(round, errors, &program);
            }
        };
        let warnings = typed.warnings.clone();
        let misread = self.misread(typed, round);
        if !misread.is_empty() {
            return self.set_aside_misread(round, misread);
        }
        if let Err(diagnostics) = self.leveled(terminal, &warnings) {
            return self.set_aside_errors(round, &diagnostics, terminal);
        }
        self.check_entry(&mut program, round, terminal)?;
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

    fn misread(&self, typed: TypedProgram, round: &Round) -> FxHashSet<ReachNode> {
        if self.notes.hold_an_import() {
            MisreadPatterns::new(PatternTypes::of(typed)).users(round.survey.open_names())
        } else {
            FxHashSet::default()
        }
    }

    fn set_aside_mistyped(
        &mut self,
        round: &Round,
        errors: RoundErrors,
        program: &Program,
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        if !self.notes.hold_an_import() {
            return self.set_aside_round(round, errors).map(|()| None);
        }
        if !errors.entered.is_empty() {
            let mut refusal = errors.entered;
            refusal.extend(self.notes_beside_errors(round, program));
            return Err(refusal);
        }
        let mistyped = errors.broken.iter();
        let mistyped = mistyped.map(|broken| ReachNode::Form(broken.form()));
        self.set_aside_misread(round, mistyped.collect())
    }

    fn notes_beside_errors(&self, round: &Round, program: &Program) -> Diagnostics {
        let patterns = MisreadPatterns::past_errors(program);
        let misread = patterns.users(round.survey.open_names());
        if misread.is_disjoint(&self.reached(round)) {
            self.notes.all()
        } else {
            self.notes.refusal_by_imports()
        }
    }

    fn set_aside_misread(
        &mut self,
        round: &Round,
        misread: FxHashSet<ReachNode>,
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        if !misread.is_disjoint(&self.reached(round)) {
            return Err(self.notes.refusal_by_imports());
        }
        let reach = round.survey.reach();
        let reaching = reach.forms_reaching(misread.into_iter().collect());
        self.request.set_aside.extend(reaching);
        Ok(None)
    }

    fn set_aside_errors(
        &mut self,
        round: &Round,
        diagnostics: &Diagnostics,
        terminal: &Terminal,
    ) -> Result<Option<CheckedModule>, Diagnostics> {
        let errors = self.located(terminal, round, diagnostics);
        self.set_aside_round(round, errors).map(|()| None)
    }

    fn check_entry(
        &self,
        program: &mut Program,
        round: &Round,
        terminal: &mut Terminal,
    ) -> Result<(), Diagnostics> {
        let Some(Ok(entry)) = round.forms.entry().filter(|_| self.notes.hold_an_import()) else {
            return Ok(());
        };
        program.enter(&entry);
        match Self::typed(program, terminal) {
            Ok(typed) => self.check_entry_patterns(typed, round),
            Err(mut refusal) => {
                refusal.retain(|diagnostic| diagnostic.severity().is_error());
                refusal.extend(self.notes_beside_errors(round, program));
                Err(refusal)
            }
        }
    }

    fn check_entry_patterns(&self, typed: TypedProgram, round: &Round) -> Result<(), Diagnostics> {
        let misread = self.misread(typed, round);
        if misread.contains(&ReachNode::Evaluation) {
            return Err(self.notes.refusal_by_imports());
        }
        Ok(())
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

    fn set_aside_round(&mut self, round: &Round, errors: RoundErrors) -> Result<(), Diagnostics> {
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
