use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::passage_sources::PassageSources;
use super::passed_struct::PassedStruct;
use super::read_passages::ReadPassages;
use super::read_trail::ReadTrail;
use crate::types::function_uses::StructPassage;
use crate::types::pinning::GivenType;
use crate::types::ty::GenericId;

pub(in crate::types::fields::settlement) struct PassageSearch<'p> {
    sources: PassageSources<'p>,
    entered: FxHashSet<GenericId>,
    to_enter: Vec<GenericId>,
    to_pass_on: Vec<(GenericId, PassedStruct, ReadTrail)>,
    passed_on_to: FxHashMap<GenericId, FxHashSet<GenericId>>,
    found: FxHashMap<GenericId, FxHashMap<PassedStruct, ReadTrail>>,
}

impl<'p> PassageSearch<'p> {
    pub(in crate::types::fields::settlement) fn new(sources: PassageSources<'p>) -> Self {
        Self {
            sources,
            entered: FxHashSet::default(),
            to_enter: Vec::new(),
            to_pass_on: Vec::new(),
            passed_on_to: FxHashMap::default(),
            found: FxHashMap::default(),
        }
    }

    pub(in crate::types::fields::settlement) fn reaching(
        mut self,
        parameters: impl Iterator<Item = GenericId>,
    ) -> ReadPassages {
        for parameter in parameters {
            self.request(parameter);
        }
        loop {
            if let Some(parameter) = self.to_enter.pop() {
                self.enter(parameter);
            } else if let Some((parameter, passed, trail)) = self.to_pass_on.pop() {
                self.pass_on(parameter, &passed, &trail);
                self.pass_on_fields(parameter, &passed, &trail);
            } else {
                return self.found_passages();
            }
        }
    }

    fn found_passages(self) -> ReadPassages {
        let found = self.found.into_iter();
        let structs = found.map(|(parameter, passed)| (parameter, passed.into_keys().collect()));
        ReadPassages::new(structs.collect())
    }

    fn request(&mut self, parameter: GenericId) {
        if self.entered.insert(parameter) {
            self.to_enter.push(parameter);
        }
    }

    fn enter(&mut self, parameter: GenericId) {
        for (given, passed_by) in self.sources.passages_to(parameter) {
            self.give(parameter, (given, passed_by), ReadTrail::default());
        }
        let holders: Vec<_> = self.sources.holders_of(parameter).collect();
        for holder in holders {
            self.request(holder);
        }
    }

    fn give(
        &mut self,
        parameter: GenericId,
        (given, passed_by): (GivenType, StructPassage),
        trail: ReadTrail,
    ) {
        match given {
            GivenType::Struct(owner, arguments) => {
                let passed = PassedStruct {
                    owner,
                    arguments,
                    passed_by,
                };
                self.add(parameter, passed, trail);
            }
            GivenType::CallerParameter(_, caller) => self.link(caller, parameter),
            GivenType::Other => {}
        }
    }

    fn link(&mut self, caller: GenericId, parameter: GenericId) {
        self.request(caller);
        if self
            .passed_on_to
            .entry(caller)
            .or_default()
            .insert(parameter)
        {
            for (passed, trail) in self.found.get(&caller).cloned().unwrap_or_default() {
                self.add(parameter, passed, trail);
            }
        }
    }

    fn add(&mut self, parameter: GenericId, passed: PassedStruct, trail: ReadTrail) {
        let found = self.found.entry(parameter).or_default();
        if let Entry::Vacant(unknown) = found.entry(passed) {
            let passed = unknown.key().clone();
            unknown.insert(trail.clone());
            self.to_pass_on.push((parameter, passed, trail));
        }
    }

    fn pass_on(&mut self, parameter: GenericId, passed: &PassedStruct, trail: &ReadTrail) {
        let receivers = self.passed_on_to.get(&parameter).cloned();
        for receiver in receivers.unwrap_or_default() {
            self.add(receiver, passed.clone(), trail.clone());
        }
    }

    fn pass_on_fields(&mut self, parameter: GenericId, holder: &PassedStruct, trail: &ReadTrail) {
        if trail.passes_through(parameter) {
            return;
        }
        for (read, given) in self.sources.read_from(parameter, holder) {
            let trail = trail.then_through(parameter);
            self.give(read, (given, holder.passed_by), trail);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::PassageSearch;
    use crate::typed_fixtures::TypedSource;
    use crate::types::DefinitionGraph;
    use crate::types::fields::FieldReaders;
    use crate::types::fields::settlement::passages::PassageSources;
    use crate::types::pinning::InstantiationReport;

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
            (passages.to(reader.owner).iter())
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
