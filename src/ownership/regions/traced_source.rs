use std::rc::Rc;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::definitions::LocalDefinitions;
use crate::types::TypedLambda;

#[derive(Clone, Copy, PartialEq)]
enum FunctionReach {
    ThroughItsResult,
    ThroughItsCaptures,
}

#[derive(Clone)]
pub(super) struct TracedSource {
    other_locals: Rc<FxHashSet<BindingId>>,
    functions: FunctionReach,
}

impl TracedSource {
    pub(super) fn captures_of(closure: &TypedLambda) -> Self {
        Self {
            other_locals: LocalDefinitions::default().of(closure),
            functions: FunctionReach::ThroughItsResult,
        }
    }

    pub(super) fn parameter_of(closure: &TypedLambda, parameter: BindingId) -> Self {
        let mut other_locals = FxHashSet::clone(&LocalDefinitions::default().of(closure));
        other_locals.remove(&parameter);
        Self {
            other_locals: Rc::new(other_locals),
            functions: FunctionReach::ThroughItsCaptures,
        }
    }

    pub(super) fn through_function_results(&self) -> Self {
        Self {
            other_locals: Rc::clone(&self.other_locals),
            functions: FunctionReach::ThroughItsResult,
        }
    }

    pub(super) fn includes(&self, binding: BindingId) -> bool {
        !self.other_locals.contains(&binding)
    }

    pub(super) fn reaches_through_function_captures(&self) -> bool {
        self.functions == FunctionReach::ThroughItsCaptures
    }
}
