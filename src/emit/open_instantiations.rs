use rustc_hash::FxHashMap;

use super::function_types::FunctionTypes;
use super::generic_callees::GenericCallees;
use super::type_argument_search::TypeArgumentSearch;
use crate::source::Span;
use crate::types::TypedExpr;

#[derive(Default)]
pub(super) struct OpenInstantiations {
    functions: FxHashMap<Span, FunctionTypes>,
}

impl OpenInstantiations {
    pub(super) fn of(callees: &GenericCallees, value: &TypedExpr) -> Self {
        if callees.result_only().is_empty() {
            return Self::default();
        }
        Self {
            functions: TypeArgumentSearch::open_functions_in(callees, value),
        }
    }

    pub(super) fn of_function(&self, function: Span) -> Option<FunctionTypes> {
        self.functions.get(&function).copied()
    }
}
