use super::binder_form::BinderForm;
use crate::core::{Binder, BinderOrigin, BindingArena, BindingId, Expr, ExprKind};
use crate::reader::Form;
use crate::scope::IntroductionScopes;

pub(super) struct BinderIntroductions<'t> {
    introductions: IntroductionScopes<'t>,
    bindings: &'t mut BindingArena,
}

impl<'t> BinderIntroductions<'t> {
    pub(super) fn new(
        introductions: IntroductionScopes<'t>,
        bindings: &'t mut BindingArena,
    ) -> Self {
        Self {
            introductions,
            bindings,
        }
    }

    pub(super) fn note_function(&mut self, local: &Binder, binder: &Form, value: &Expr) {
        if matches!(value.kind(), ExprKind::Fn(_)) {
            self.note(local.binding, BinderForm::of(binder).name);
        }
    }

    pub(super) fn note(&mut self, binding: BindingId, name: &Form) {
        if self.introductions.carried_by_binder(name) {
            self.bindings.set_origin(binding, BinderOrigin::Introduced);
        }
    }
}
