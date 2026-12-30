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
        if callees.open_functions().is_empty() {
            return Self::default();
        }
        let search = TypeArgumentSearch::in_function(value, program, callees);
        Self {
            functions: search.open_functions(),
        }
    }

    pub(super) fn of_function(&self, function: Span) -> Option<&OpenInstantiation> {
        self.functions.get(&function)
    }
}
