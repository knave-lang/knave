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
enum SourceBindings {
    CapturesBeside(Rc<FxHashSet<BindingId>>),
    Parameter(BindingId),
}

#[derive(Clone)]
pub(super) struct TracedSource {
    bindings: SourceBindings,
    functions: FunctionReach,
}

impl TracedSource {
    pub(super) fn captures_of(closure: &TypedLambda) -> Self {
        let own_locals = LocalDefinitions::default().of(closure);
        Self {
            bindings: SourceBindings::CapturesBeside(own_locals),
            functions: FunctionReach::ThroughItsResult,
        }
    }

    pub(super) fn parameter(parameter: BindingId) -> Self {
        Self {
            bindings: SourceBindings::Parameter(parameter),
            functions: FunctionReach::ThroughItsCaptures,
        }
    }

    pub(super) fn through_function_results(&self) -> Self {
        Self {
            bindings: self.bindings.clone(),
            functions: FunctionReach::ThroughItsResult,
        }
    }

    pub(super) fn includes(&self, binding: BindingId) -> bool {
        match &self.bindings {
            SourceBindings::CapturesBeside(own_locals) => !own_locals.contains(&binding),
            SourceBindings::Parameter(parameter) => *parameter == binding,
        }
    }

    pub(super) fn reaches_through_function_captures(&self) -> bool {
        self.functions == FunctionReach::ThroughItsCaptures
    }
}
