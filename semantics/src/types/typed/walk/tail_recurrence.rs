use rustc_hash::FxHashSet;

use super::tail_calls::TailCalls;
use crate::core::BindingId;
use crate::types::passing::ParamMode;
use crate::types::typed::{TypedArgument, TypedLambda};

#[derive(Default)]
pub struct TailRecurrence {
    next_value_modes: Vec<ParamMode>,
    tail_calls: FxHashSet<*const TypedArgument>,
}

impl TailRecurrence {
    pub fn of(function: BindingId, lambda: &TypedLambda, next_value_modes: Vec<ParamMode>) -> Self {
        let tail_calls = TailCalls::of(Some(function), lambda)
            .arguments()
            .iter()
            .map(|arguments| arguments.as_ptr())
            .collect();
        Self {
            next_value_modes,
            tail_calls,
        }
    }

    pub fn next_value_modes(&self) -> &[ParamMode] {
        &self.next_value_modes
    }

    pub fn is_tail_call(&self, arguments: &[TypedArgument]) -> bool {
        self.tail_calls.contains(&arguments.as_ptr())
    }
}
