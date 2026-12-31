use std::rc::Rc;

use crate::diagnostic::Diagnostic;
use crate::reader::{Form, FormKind, Symbol};
use crate::source::Span;

pub(super) struct TrialForm {
    form: Form,
    term: Form,
}

impl TrialForm {
    const STAND_IN: &'static str = "stand-in";

    pub(super) fn naming(written: &Form, term: Rc<str>) -> Option<Self> {
        let Some(items) = written.as_list() else {
            let term = Self::renamed(written, term)?;
            return Some(Self {
                form: term.clone(),
                term,
            });
        };
        let (unknown, arguments) = items.split_first()?;
        let term = Self::renamed(unknown, term)?;
        let call = [std::slice::from_ref(&term), arguments].concat();
        Some(Self {
            form: Form::new(FormKind::List(call.into()), written.span()),
            term,
        })
    }

    pub(super) fn form(&self) -> &Form {
        &self.form
    }

    pub(super) fn as_argument(&self) -> Form {
        let call = vec![self.stand_in(), self.form.clone()];
        Form::new(FormKind::List(call.into()), self.form.span())
    }

    pub(super) fn stand_in(&self) -> Form {
        Self::renamed(&self.term, Rc::from(Self::STAND_IN)).expect("the term is a symbol")
    }

    pub(super) fn argument_at(&self, error: &Diagnostic) -> Option<Form> {
        let arguments = self.form.as_list()?.get(1..)?;
        error
            .labels()
            .find_map(|label| Self::innermost_at(arguments, label.span()))
            .cloned()
    }

    pub(super) fn standing_in_for(&self, argument: &Form) -> Self {
        Self {
            form: Self::replacing(&self.form, argument, &self.stand_in()),
            term: self.term.clone(),
        }
    }

    fn renamed(symbol: &Form, name: Rc<str>) -> Option<Form> {
        let scopes = symbol.as_symbol()?.scopes().clone();
        let renamed = FormKind::Symbol(Symbol::with_scopes(name, scopes));
        Some(Form::new(renamed, symbol.span()))
    }

    fn innermost_at(forms: &[Form], span: Span) -> Option<&Form> {
        let form = forms.iter().find(|form| form.span().contains(span))?;
        let inner = form
            .as_list()
            .and_then(|items| Self::innermost_at(items, span));
        inner.or(Some(form))
    }

    fn replacing(form: &Form, argument: &Form, stand_in: &Form) -> Form {
        if form.is_same_form(argument) {
            return stand_in.clone().located_at(argument.span());
        }
        let Some(items) = form.as_list() else {
            return form.clone();
        };
        let items = items
            .iter()
            .map(|item| Self::replacing(item, argument, stand_in))
            .collect();
        Form::new(FormKind::List(items), form.span())
    }
}
