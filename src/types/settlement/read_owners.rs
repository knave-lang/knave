use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::fields::{FieldReader, PossiblyPrivateRead};
use crate::types::pinning::InstantiationReport;
use crate::types::reaching_structs::ReachingStructs;
use crate::types::ty::{GenericId, Type};

pub(super) struct ReadOwners {
    report: InstantiationReport,
    functions: FxHashMap<GenericId, BTreeSet<BindingId>>,
}

impl ReadOwners {
    pub(super) fn new(report: InstantiationReport, readers: Vec<FieldReader>) -> Self {
        let mut functions: FxHashMap<GenericId, BTreeSet<BindingId>> = FxHashMap::default();
        for reader in readers {
            let of_owner = functions.entry(reader.owner).or_default();
            of_owner.insert(reader.binding);
        }
        Self { report, functions }
    }

    pub(super) fn of(&self, read: &PossiblyPrivateRead) -> BTreeSet<BindingId> {
        match read.owner() {
            Type::Named(owner, _) => BTreeSet::from([*owner]),
            Type::Generic(generic) => self.reaching(*generic),
            _ => BTreeSet::new(),
        }
    }

    fn reaching(&self, generic: GenericId) -> BTreeSet<BindingId> {
        (self.functions.get(&generic).into_iter().flatten())
            .flat_map(|function| ReachingStructs::new(&self.report).passed_to(*function, generic))
            .map(|(owner, _)| owner)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::ReadOwners;
    use crate::core::{FieldLabel, FieldSpelling, WritingModule};
    use crate::types::fields::{FieldReaders, PossiblyPrivateRead};
    use crate::types::macros::MacroCallSites;
    use crate::types::pinning::InstantiationReport;
    use crate::types::{DefinitionGraph, Type, TypedSource};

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
            let read = PossiblyPrivateRead::new(Type::Generic(reader.owner), Self::label());
            let report = InstantiationReport::of(program, &graph, &typed);
            (ReadOwners::new(report, readers).of(&read).into_iter())
                .map(|owner| typed.bindings.get(owner).name().to_string())
                .collect()
        }

        fn label() -> FieldLabel {
            FieldLabel {
                name: "age".into(),
                span: MacroCallSites::span(0),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::default(),
            }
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
