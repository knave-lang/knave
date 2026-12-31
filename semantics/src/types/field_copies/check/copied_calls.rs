use std::rc::Rc;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::field_copies::{CopiedBindings, CopyKey, CopyPlan, CopySite, SiteReadings};

#[derive(Default)]
pub(in crate::types) struct CopiedCalls {
    plan: Rc<CopyPlan>,
    entered: Option<CopyKey>,
    type_text: Option<Span>,
    readings: SiteReadings,
}

impl CopiedCalls {
    pub(in crate::types::field_copies) fn new(plan: Rc<CopyPlan>) -> Self {
        Self {
            plan,
            ..Self::default()
        }
    }

    pub(in crate::types) fn enter(&mut self, copy: Option<&CopyKey>) {
        self.entered = copy.cloned();
    }

    pub(in crate::types) fn copy_any(&self, functions: &[BindingId]) -> bool {
        let copying = self.plan.copying();
        functions.iter().any(|function| copying.contains(function))
    }

    pub(in crate::types) fn callee_at(
        &mut self,
        function: BindingId,
        span: Span,
        copied: &CopiedBindings,
    ) -> BindingId {
        if !self.plan.serves(function) {
            return function;
        }
        let site = CopySite {
            caller: self.entered.clone(),
            type_text: self.type_text,
            reader: function,
            span,
        };
        let reading = self.readings.next(&site);
        let taken = self.plan.sites().taken_at(&site, reading);
        (taken.and_then(|key| copied.binding_of(key))).unwrap_or(function)
    }

    pub(in crate::types) fn enter_type_text(&mut self, form: Option<Span>) -> Option<Span> {
        std::mem::replace(&mut self.type_text, form)
    }

    pub(in crate::types::field_copies) fn plan(&self) -> Rc<CopyPlan> {
        Rc::clone(&self.plan)
    }
}
