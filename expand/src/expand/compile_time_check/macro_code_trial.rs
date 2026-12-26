mod state_before_trial;

use std::rc::Rc;

use crate::core::{KernelForm, Lambda};
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::shape::Shape;
use crate::reader::{Form, FormKind, Symbol};
use crate::source::Span;
use state_before_trial::StateBeforeTrial;

pub(in crate::expand) struct MacroCodeTrial<'e, 'x> {
    expander: &'e mut Expander<'x>,
    place: &'e Symbol,
    span: Span,
}

impl<'e, 'x> MacroCodeTrial<'e, 'x> {
    const ARGUMENTS: [&'static str; 3] = ["trial-first", "trial-second", "trial-third"];

    pub(in crate::expand) fn new(
        expander: &'e mut Expander<'x>,
        place: &'e Symbol,
        place_span: Span,
    ) -> Self {
        let start = place_span.range().start;
        Self {
            expander,
            place,
            span: Span::new(place_span.source(), start..start),
        }
    }

    pub(in crate::expand) fn runs(&mut self, term: Rc<str>) -> bool {
        let calls = self.calls_of(term);
        let saved = StateBeforeTrial::of(self.expander);
        let refused = calls.into_iter().any(|call| self.is_refused(call));
        saved.restore(self.expander);
        !refused
    }

    fn calls_of(&self, term: Rc<str>) -> Vec<Form> {
        let term = self.symbol(term);
        let arguments = self.arguments();
        let clause = self.list(vec![arguments[1].clone(), arguments[1].clone()]);
        (0..=arguments.len())
            .map(|count| arguments[..count].to_vec())
            .chain([vec![arguments[0].clone(), clause]])
            .map(|arguments| self.list([vec![term.clone()], arguments].concat()))
            .collect()
    }

    fn is_refused(&mut self, call: Form) -> bool {
        self.lowered(call)
            .is_ok_and(|lambda| self.expander.check_compile_time(&lambda).is_err())
    }

    fn lowered(&mut self, call: Form) -> Result<Lambda, Diagnostic> {
        let parameters = self.list(self.arguments());
        let shape = Shape::new(KernelForm::Macro, &call);
        self.expander
            .lower_lambda(&shape, &parameters, std::slice::from_ref(&call))
    }

    fn arguments(&self) -> Vec<Form> {
        Self::ARGUMENTS
            .map(|name| self.symbol(Rc::from(name)))
            .to_vec()
    }

    fn symbol(&self, name: Rc<str>) -> Form {
        let symbol = Symbol::with_scopes(name, self.place.scopes().clone());
        Form::new(FormKind::Symbol(symbol), self.span)
    }

    fn list(&self, items: Vec<Form>) -> Form {
        Form::new(FormKind::List(items), self.span)
    }
}
