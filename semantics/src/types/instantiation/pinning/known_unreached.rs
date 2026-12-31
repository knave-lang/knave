use std::rc::Rc;

use super::unreached_bodies::UnreachedBodies;
use super::unreached_functions::UnreachedFunctions;
use super::unreached_search::UnreachedSearch;
use crate::types::program::DefinitionGraph;
use crate::types::typed::TypedProgram;

#[derive(Clone, Default)]
pub struct KnownUnreached {
    functions: Option<Rc<UnreachedFunctions>>,
}

impl KnownUnreached {
    pub(in crate::types) fn no_function() -> Self {
        Self {
            functions: Some(Rc::default()),
        }
    }

    pub(in crate::types) fn functions(&self) -> Rc<UnreachedFunctions> {
        self.functions.clone().unwrap_or_default()
    }

    pub fn bodies_in(&self, graph: &DefinitionGraph) -> UnreachedBodies {
        UnreachedBodies::among(graph, &self.functions())
    }

    pub(in crate::types) fn find_once_in(&mut self, typed: &TypedProgram, graph: &DefinitionGraph) {
        self.functions
            .get_or_insert_with(|| Rc::new(UnreachedSearch::new(typed, graph).found()));
    }

    pub(in crate::types) fn record_in(&self, typed: &mut TypedProgram) {
        typed.ownership.reach.unreached = self.functions();
    }
}

#[cfg(test)]
mod tests {
    use super::KnownUnreached;
    use crate::typed_fixtures::TypedSource;
    use crate::types::DefinitionGraph;

    struct SpareFixture {
        source: TypedSource,
    }

    impl SpareFixture {
        fn new() -> Self {
            Self {
                source: TypedSource::expand("(defn spare (x) x)\n(defn main () (println 1))"),
            }
        }

        fn includes_spare_after_a_search_from(&self, mut known: KnownUnreached) -> bool {
            let graph = DefinitionGraph::of(self.source.program());
            known.find_once_in(&self.source.check(&graph), &graph);
            (known.functions()).include(self.source.binding_named("spare"))
        }
    }

    #[test]
    fn a_first_search_finds_a_function_without_a_caller() {
        let fixture = SpareFixture::new();
        assert!(fixture.includes_spare_after_a_search_from(KnownUnreached::default()));
    }

    #[test]
    fn known_functions_are_never_searched_again() {
        let fixture = SpareFixture::new();
        assert!(!fixture.includes_spare_after_a_search_from(KnownUnreached::no_function()));
    }
}
