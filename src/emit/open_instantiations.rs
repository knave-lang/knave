use rustc_hash::FxHashMap;

use super::generic_callees::GenericCallees;
use super::open_instantiation::OpenInstantiation;
use super::type_argument_search::TypeArgumentSearch;
use super::untyped::{FixedTypeArguments, LiteralSuffixes};
use crate::source::Span;
use crate::types::stated_types::LocalSources;

#[derive(Default)]
pub(super) struct OpenInstantiations {
    functions: FxHashMap<Span, OpenInstantiation>,
}

impl OpenInstantiations {
    pub(super) fn of(
        sources: &LocalSources,
        callees: &GenericCallees,
        suffixes: &LiteralSuffixes,
    ) -> Self {
        if callees.open_functions().is_empty() {
            return Self::default();
        }
        let search = TypeArgumentSearch::in_function(sources, callees, suffixes);
        Self {
            functions: search.open_functions(),
        }
    }

    pub(super) fn written_type_arguments(&self) -> FixedTypeArguments {
        let arguments = (self.functions.iter()).flat_map(|(function, instantiation)| {
            (instantiation.parameters()).map(|parameter| (*function, parameter))
        });
        FixedTypeArguments::new(arguments.collect())
    }

    pub(super) fn of_function(&self, function: Span) -> Option<&OpenInstantiation> {
        self.functions.get(&function)
    }
}
