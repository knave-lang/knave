use rustc_hash::FxHashMap;

use super::copy_failure::CopyFailure;
use super::copy_key::CopyKey;
use super::copy_plan::CopyPlan;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::program::{Definition, DefinitionGraph};

pub(super) struct CheckedReaders<'g> {
    plan: &'g CopyPlan,
    readers: FxHashMap<BindingId, &'g Definition<'g>>,
}

impl<'g> CheckedReaders<'g> {
    pub(super) fn new(plan: &'g CopyPlan, graph: &'g DefinitionGraph<'g>) -> Self {
        let readers =
            (graph.definitions().iter()).map(|definition| (definition.binding, definition));
        Self {
            plan,
            readers: readers.collect(),
        }
    }

    pub(super) fn failure(&self, family: &[CopyKey], problem: Diagnostic) -> CopyFailure<'g> {
        let span = problem.primary().span();
        let failed = (family.iter()).find(|key| self.readers[&key.reader()].span.contains(span));
        let key = failed.unwrap_or(&family[0]);
        CopyFailure {
            copy: (self.plan.copies().get(key)).expect("the plan holds each checked copy"),
            reader: self.readers[&key.reader()],
            problem,
        }
    }
}
