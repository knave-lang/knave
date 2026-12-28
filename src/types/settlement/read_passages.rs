use rustc_hash::FxHashMap;

use super::passed_struct::PassedStruct;
use super::read_trail::ReadTrail;
use crate::types::ty::GenericId;

pub(super) struct ReadPassages {
    by_parameter: FxHashMap<GenericId, FxHashMap<PassedStruct, ReadTrail>>,
}

impl ReadPassages {
    pub(super) fn new(
        by_parameter: FxHashMap<GenericId, FxHashMap<PassedStruct, ReadTrail>>,
    ) -> Self {
        Self { by_parameter }
    }

    pub(super) fn to(&self, parameter: GenericId) -> impl Iterator<Item = &PassedStruct> {
        (self.by_parameter.get(&parameter).into_iter()).flat_map(FxHashMap::keys)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::passage_search::PassageSearch;
    use super::super::passage_sources::PassageSources;
    use crate::types::fields::FieldReaders;
    use crate::types::pinning::InstantiationReport;
    use crate::types::{DefinitionGraph, TypedSource};

    struct ReadersFixture {
        source: TypedSource,
    }

    impl ReadersFixture {
        fn new() -> Self {
            Self {
                source: TypedSource::expand(
                    "(defstruct cat :age int)
                     (defstruct dog :age int)
                     (defstruct fox :age int)
                     (defn first-age (x) (:age x))
                     (defn second-age (x) (:age x))
                     (defn main ()
                       (println (first-age (->cat 1)) (first-age (->fox 1)))
                       (println (second-age (->dog 1)) (second-age (->fox 1))))",
                ),
            }
        }

        fn owners_read_by(&self, function: &str) -> BTreeSet<String> {
            let program = self.source.program();
            let graph = DefinitionGraph::of(program);
            let typed = self.source.check(&graph);
            let function = self.source.binding_named(function);
            let readers = FieldReaders::of(&typed);
            let reader = (readers.iter().find(|reader| reader.binding == function))
                .expect("the function reads a field");
            let report = InstantiationReport::of(program, &graph, &typed);
            let search = PassageSearch::new(PassageSources::new(&typed, &report));
            let passages = search.reaching(std::iter::once(reader.owner));
            (passages.to(reader.owner))
                .map(|passed| passed.owner)
                .map(|owner| typed.bindings.get(owner).name().to_string())
                .collect()
        }
    }

    #[test]
    fn a_read_finds_only_the_structs_that_its_own_function_takes() {
        let readers = ReadersFixture::new();
        assert_eq!(
            readers.owners_read_by("second-age"),
            BTreeSet::from(["dog", "fox"].map(String::from))
        );
    }
}
