use rustc_hash::FxHashMap;

use super::generic_callees::GenericCallees;
use super::open_instantiation::OpenInstantiation;
use super::type_argument_search::TypeArgumentSearch;
use crate::source::Span;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct OpenInstantiations {
    functions: FxHashMap<Span, OpenInstantiation>,
}

impl OpenInstantiations {
    pub(super) fn of(program: &TypedProgram, callees: &GenericCallees, value: &TypedExpr) -> Self {
        let result_only = callees.result_only();
        if result_only.is_empty() {
            return Self::default();
        }
        let search = TypeArgumentSearch::new(program, callees.plan(), result_only);
        Self {
            functions: search.open_functions_in(value),
        }
    }

    pub(super) fn of_function(&self, function: Span) -> Option<&OpenInstantiation> {
        self.functions.get(&function)
    }
}
