mod trial_form;

use std::rc::Rc;

use crate::core::KernelForm;
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::names::WrittenUse;
use crate::expand::recur_check::RecurCheck;
use crate::expand::shape::Shape;
use crate::expand::state_before_trial::StateBeforeTrial;
use crate::reader::{Form, FormKind};
use crate::scope::RecordedUses;
use trial_form::TrialForm;

pub(in crate::expand) struct MacroCodeTrial<'e, 'x> {
    expander: &'e mut Expander<'x>,
    written: &'e WrittenUse,
}

impl<'e, 'x> MacroCodeTrial<'e, 'x> {
    pub(in crate::expand) fn new(expander: &'e mut Expander<'x>, written: &'e WrittenUse) -> Self {
        Self { expander, written }
    }

    pub(in crate::expand) fn runs(&mut self, term: Rc<str>) -> bool {
        let Some(form) = TrialForm::naming(self.written.form(), term) else {
            return false;
        };
        let before = StateBeforeTrial::undoing_lowered_definitions(self.expander);
        self.enter();
        let runs = self.runs_without_argument_errors(form);
        before.restore(self.expander);
        runs
    }

    fn enter(&mut self) {
        self.expander.reports.naming.enter_trial();
        RecordedUses::of(&mut self.expander.tables.table).pause();
    }

    fn runs_without_argument_errors(&mut self, mut form: TrialForm) -> bool {
        while let Err(error) = self.checked(&form, &self.positioned(&form)) {
            let Some(argument) = self.argument_at_fault(&form, &error) else {
                return false;
            };
            form = form.standing_in_for(&argument);
        }
        true
    }

    fn argument_at_fault(&mut self, trial: &TrialForm, error: &Diagnostic) -> Option<Form> {
        if RecurCheck::reported(error) {
            return None;
        }
        trial
            .argument_at(error)
            .filter(|argument| self.has_own_error(trial, argument))
    }

    fn has_own_error(&mut self, trial: &TrialForm, argument: &Form) -> bool {
        self.checked(trial, argument)
            .is_err_and(|error| !RecurCheck::reported(&error))
    }

    fn positioned(&self, trial: &TrialForm) -> Form {
        match self.written {
            WrittenUse::BodyItem(_) => trial.form().clone(),
            WrittenUse::Expression(_) => trial.as_argument(),
        }
    }

    fn checked(&mut self, trial: &TrialForm, body: &Form) -> Result<(), Diagnostic> {
        let parameters = Form::new(FormKind::List(vec![trial.stand_in()].into()), body.span());
        let shape = Shape::new(KernelForm::Macro, body);
        let lambda = self
            .expander
            .lower_lambda(&shape, &parameters, std::slice::from_ref(body))?;
        RecurCheck::outside().block(&lambda.body)?;
        self.expander.check_compile_time(&lambda)
    }
}
