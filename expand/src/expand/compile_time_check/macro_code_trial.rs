mod state_before_trial;
mod trial_form;

use std::rc::Rc;

use crate::core::KernelForm;
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::names::WrittenUse;
use crate::expand::shape::Shape;
use crate::reader::{Form, FormKind};
use state_before_trial::StateBeforeTrial;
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
        let saved = StateBeforeTrial::of(self.expander);
        let runs = self.runs_without_argument_errors(form);
        saved.restore(self.expander);
        runs
    }

    fn runs_without_argument_errors(&mut self, mut form: TrialForm) -> bool {
        while let Err(error) = self.checked(&form, &self.positioned(&form)) {
            let argument = form
                .argument_at(&error)
                .filter(|argument| self.checked(&form, argument).is_err());
            let Some(argument) = argument else {
                return false;
            };
            form = form.standing_in_for(&argument);
        }
        true
    }

    fn positioned(&self, trial: &TrialForm) -> Form {
        match self.written {
            WrittenUse::BodyItem(_) => trial.form().clone(),
            WrittenUse::Expression(_) => trial.as_argument(),
        }
    }

    fn checked(&mut self, trial: &TrialForm, body: &Form) -> Result<(), Diagnostic> {
        let parameters = Form::new(FormKind::List(vec![trial.stand_in()]), body.span());
        let shape = Shape::new(KernelForm::Macro, body);
        let lambda = self
            .expander
            .lower_lambda(&shape, &parameters, std::slice::from_ref(body))?;
        self.expander.check_compile_time(&lambda)
    }
}
