use std::borrow::Cow;
use std::slice;

use crate::core::BindingId;
use crate::reader::Form;
use crate::scope::{ChainPrefix, LocalScope, ScopeChain};

pub(super) struct RestOfBody<'forms> {
    forms: slice::Iter<'forms, Form>,
    let_scopes: ScopeChain,
    failed_bindings: Vec<BindingId>,
}

impl<'forms> RestOfBody<'forms> {
    pub(super) fn new(forms: &'forms [Form]) -> Self {
        Self {
            forms: forms.iter(),
            let_scopes: ScopeChain::default(),
            failed_bindings: Vec::new(),
        }
    }

    pub(super) fn splice<'spliced>(&self, forms: &'spliced [Form]) -> RestOfBody<'spliced> {
        RestOfBody {
            forms: forms.iter(),
            let_scopes: self.let_scopes.clone(),
            failed_bindings: Vec::new(),
        }
    }

    pub(super) fn add_scope(&mut self, scope: LocalScope) {
        self.let_scopes.push(scope);
    }

    pub(super) fn as_later_form(&self, form: &Form) -> Form {
        let prefix = self
            .let_scopes
            .prefix()
            .expect("a failed name binds after its own scope joins the body");
        Self::prefixed(form, &prefix)
    }

    pub(super) fn record_failed_binding(&mut self, binding: BindingId) {
        self.failed_bindings.push(binding);
    }

    pub(super) fn take_failed_bindings(&mut self) -> Vec<BindingId> {
        std::mem::take(&mut self.failed_bindings)
    }

    fn prefixed(form: &Form, prefix: &ChainPrefix) -> Form {
        let mut form = form.clone();
        form.add_prefix(prefix);
        form
    }
}

impl<'forms> Iterator for RestOfBody<'forms> {
    type Item = Cow<'forms, Form>;

    fn next(&mut self) -> Option<Self::Item> {
        let form = self.forms.next()?;
        match self.let_scopes.prefix() {
            Some(prefix) => Some(Cow::Owned(Self::prefixed(form, &prefix))),
            None => Some(Cow::Borrowed(form)),
        }
    }
}
