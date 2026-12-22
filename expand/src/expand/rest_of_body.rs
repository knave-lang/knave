use std::borrow::Cow;
use std::slice;

use crate::core::BindingId;
use crate::reader::Form;
use crate::scope::{Scope, ScopeChain};

pub(super) struct RestOfBody<'forms> {
    forms: slice::Iter<'forms, Form>,
    scopes: ScopeChain,
    failed_bindings: Vec<BindingId>,
}

impl<'forms> RestOfBody<'forms> {
    pub(super) fn new(forms: &'forms [Form]) -> Self {
        Self {
            forms: forms.iter(),
            scopes: ScopeChain::default(),
            failed_bindings: Vec::new(),
        }
    }

    pub(super) fn within(scope: Scope, forms: &'forms [Form]) -> Self {
        let mut rest_of_body = Self::new(forms);
        rest_of_body.add_scope(scope);
        rest_of_body
    }

    pub(super) fn splice<'spliced>(&self, forms: &'spliced [Form]) -> RestOfBody<'spliced> {
        RestOfBody {
            forms: forms.iter(),
            scopes: self.scopes.clone(),
            failed_bindings: Vec::new(),
        }
    }

    pub(super) fn add_scope(&mut self, scope: Scope) {
        self.scopes.push(scope);
    }

    pub(super) fn as_later_form(&self, form: &Form) -> Form {
        self.scoped(form)
            .expect("a failed name binds after its own scope joins the body")
    }

    pub(super) fn record_failed_binding(&mut self, binding: BindingId) {
        self.failed_bindings.push(binding);
    }

    pub(super) fn take_failed_bindings(&mut self) -> Vec<BindingId> {
        std::mem::take(&mut self.failed_bindings)
    }

    fn scoped(&self, form: &Form) -> Option<Form> {
        let mut scoped = form.clone();
        match self.scopes.only_scope() {
            Some(scope) => scoped.add_scope(scope),
            None => scoped.add_prefix(&self.scopes.prefix()?),
        }
        Some(scoped)
    }
}

impl<'forms> Iterator for RestOfBody<'forms> {
    type Item = Cow<'forms, Form>;

    fn next(&mut self) -> Option<Self::Item> {
        let form = self.forms.next()?;
        Some(self.scoped(form).map_or(Cow::Borrowed(form), Cow::Owned))
    }
}
