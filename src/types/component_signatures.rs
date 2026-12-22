use rustc_hash::FxHashMap;

use super::ty::{Scheme, Type};
use crate::core::{BindingId, ClosureKind};
use crate::diagnostic::Diagnostic;

#[derive(Default)]
pub(super) struct ComponentSignatures {
    lowered: FxHashMap<BindingId, Scheme>,
    refusals: FxHashMap<BindingId, Diagnostic>,
}

impl ComponentSignatures {
    pub(super) fn record_lowered(&mut self, binding: BindingId, scheme: Scheme) {
        self.lowered.insert(binding, scheme);
    }

    pub(super) fn record_refusal(&mut self, binding: BindingId, refusal: &Diagnostic) {
        self.refusals.insert(binding, refusal.clone());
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

    pub(super) fn writes_function_result(&self, binding: BindingId) -> bool {
        matches!(
            self.get(binding).map(|signature| &signature.body),
            Some(Type::Function(_, _, result))
                if matches!(result.as_ref(), Type::Function(kind, _, _) if *kind != ClosureKind::Fn)
        )
    }

    pub(super) fn unrepeated(&self, binding: BindingId, problem: Diagnostic) -> Option<Diagnostic> {
        (!self.repeats_refusal(binding, &problem)).then_some(problem)
    }

    fn repeats_refusal(&self, binding: BindingId, problem: &Diagnostic) -> bool {
        self.refusals.get(&binding).is_some_and(|refusal| {
            refusal.code() == problem.code() && refusal.title() == problem.title()
        })
    }
}
