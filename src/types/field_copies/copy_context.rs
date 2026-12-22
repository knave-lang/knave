use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::copy_plan::CopyPlan;
use super::planned_copy::PlannedCopy;
use super::waived_scheme::WaivedScheme;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::fields::FieldTraitBindings;
use crate::types::ty::Scheme;

#[derive(Default)]
pub(in crate::types) struct CopyContext {
    plan: Rc<CopyPlan>,
    open_reads: FxHashSet<Span>,
}

impl CopyContext {
    pub(in crate::types) fn new(plan: Rc<CopyPlan>) -> Self {
        Self {
            plan,
            open_reads: FxHashSet::default(),
        }
    }

    pub(in crate::types) fn enter(&mut self, copy: &PlannedCopy) {
        self.open_reads = copy.reads.iter().map(|read| read.span).collect();
    }

    pub(in crate::types) fn leave(&mut self) {
        self.open_reads.clear();
    }

    pub(in crate::types) fn replace_plan(&mut self, plan: Rc<CopyPlan>) -> Rc<CopyPlan> {
        std::mem::replace(&mut self.plan, plan)
    }

    pub(in crate::types) fn reads_openly(&self, read: Span) -> bool {
        self.open_reads.contains(&read)
    }

    pub(in crate::types) fn copies_any(&self, definitions: &[BindingId]) -> bool {
        self.plan.copies_any(definitions)
    }

    pub(in crate::types) fn called_scheme(
        &self,
        (callee, scheme): (BindingId, Scheme),
        callers: &[BindingId],
        fields: &FieldTraitBindings,
    ) -> Scheme {
        if self.plan.waives_bounds(callee, callers) {
            WaivedScheme::new(&scheme, fields).without_bounds_on_reads()
        } else {
            scheme
        }
    }
}
