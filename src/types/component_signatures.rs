use rustc_hash::FxHashMap;

use super::ty::Scheme;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub(super) struct ComponentSignatures {
    lowered: FxHashMap<BindingId, Scheme>,
    unlowered: FxHashMap<BindingId, Diagnostic>,
}

impl ComponentSignatures {
    pub(super) fn lower(&mut self, binding: BindingId, scheme: Scheme) {
        self.lowered.insert(binding, scheme);
    }

    pub(super) fn refuse(&mut self, binding: BindingId, problem: &Diagnostic) {
        self.unlowered.insert(binding, problem.clone());
    }

    pub(super) fn get(&self, binding: BindingId) -> Option<&Scheme> {
        self.lowered.get(&binding)
    }

    pub(super) fn most_params(&self) -> usize {
        (self.lowered.values())
            .map(|scheme| scheme.params.len())
            .max()
            .unwrap_or_default()
    }

    pub(super) fn unrepeated(&self, binding: BindingId, problem: Diagnostic) -> Diagnostics {
        let mut reported = Diagnostics::default();
        if !self.repeats_refusal(binding, &problem) {
            reported.push(problem);
        }
        reported
    }

    fn repeats_refusal(&self, binding: BindingId, problem: &Diagnostic) -> bool {
        self.unlowered.get(&binding).is_some_and(|refusal| {
            refusal.code() == problem.code() && refusal.title() == problem.title()
        })
    }
}
