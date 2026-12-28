use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::expand::Program;
use crate::types::fields::{FieldReader, FieldReaders};
use crate::types::function_uses::NamedUse;
use crate::types::generalization::MentionedGenerics;
use crate::types::graph::DefinitionGraph;
use crate::types::pinning::InstantiationReport;
use crate::types::reaching_structs::{Passages, ReachedStruct, ReachingStructs};
use crate::types::scheme_match::SchemeMatch;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;
use crate::types::unborrowed::Unborrowed;

type ReadersByGeneric = FxHashMap<GenericId, Vec<FieldReader>>;

pub(super) struct ReadPassages<'p> {
    typed: &'p TypedProgram,
    report: InstantiationReport,
    by_owner: ReadersByGeneric,
    by_read: ReadersByGeneric,
}

struct PassageWalk<'r, 'p> {
    passages: &'r ReadPassages<'p>,
    followed: FxHashSet<(BindingId, GenericId)>,
}

impl<'p> ReadPassages<'p> {
    pub(super) fn of(program: &Program, graph: &DefinitionGraph, typed: &'p TypedProgram) -> Self {
        let mut by_owner = ReadersByGeneric::default();
        let mut by_read = ReadersByGeneric::default();
        for reader in FieldReaders::of(typed) {
            for read in MentionedGenerics::of(&reader.read).into_ids() {
                by_read.entry(read).or_default().push(reader.clone());
            }
            let of_owner = by_owner.entry(reader.owner).or_default();
            if of_owner.iter().all(|known| known.binding != reader.binding) {
                of_owner.push(reader);
            }
        }
        Self {
            typed,
            report: InstantiationReport::of(program, graph, typed),
            by_owner,
            by_read,
        }
    }

    pub(super) fn readers_over(&self, generic: GenericId) -> &[FieldReader] {
        (self.by_owner.get(&generic)).map_or(&[], Vec::as_slice)
    }

    pub(super) fn to(&self, generic: GenericId) -> Passages {
        let mut found = Passages::default();
        for reader in self.readers_over(generic) {
            found.add(PassageWalk::new(self).to(reader.binding, generic));
        }
        found
    }

    fn yielding(&self, (binding, generic): (BindingId, GenericId)) -> Vec<&FieldReader> {
        let readers = self.by_read.get(&generic).into_iter().flatten();
        readers.filter(|reader| reader.binding == binding).collect()
    }

    fn read_from(
        &self,
        (owner, arguments): &ReachedStruct,
        reader: &FieldReader,
        generic: GenericId,
    ) -> Option<Type> {
        let holder = self.typed.declarations.types().structs.get(*owner)?;
        let declared = holder.instantiated_field(&reader.field, arguments)?;
        let mut bound = FxHashMap::default();
        SchemeMatch::bind(&reader.read, &declared, &mut bound);
        bound.remove(&generic)
    }
}

impl<'r, 'p> PassageWalk<'r, 'p> {
    fn new(passages: &'r ReadPassages<'p>) -> Self {
        Self {
            passages,
            followed: FxHashSet::default(),
        }
    }

    fn to(&mut self, binding: BindingId, generic: GenericId) -> Passages {
        if !self.followed.insert((binding, generic)) {
            return Passages::default();
        }
        let report = &self.passages.report;
        let mut found = ReachingStructs::new(report).passages_to(binding, generic);
        let mut parameters = found.passed_on_by.clone();
        parameters.insert((binding, generic));
        for parameter in parameters {
            for reader in self.passages.yielding(parameter) {
                found.add(self.through_field(reader, parameter.1));
            }
        }
        found
    }

    fn through_field(&mut self, reader: &FieldReader, generic: GenericId) -> Passages {
        let holders = self.to(reader.binding, reader.owner);
        let mut found = Passages {
            relaying: holders.relaying,
            ..Passages::default()
        };
        for (holder, passed_by) in &holders.fixing {
            if let Some(read) = self.passages.read_from(holder, reader, generic) {
                found.add(self.of_read(&read, *passed_by));
            }
        }
        found
    }

    fn of_read(&mut self, read: &Type, passed_by: NamedUse) -> Passages {
        match Unborrowed::of(read) {
            Type::Named(owner, arguments) => Passages {
                fixing: vec![((*owner, arguments.clone()), passed_by)],
                ..Passages::default()
            },
            Type::Generic(caller) => {
                let mut found = self.to(passed_by.enclosing, *caller);
                found.relaying.push(passed_by);
                found
            }
            _ => Passages::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::ReadPassages;
    use crate::types::fields::FieldReaders;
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
            let passages = ReadPassages::of(program, &graph, &typed).to(reader.owner);
            (passages.fixing.iter())
                .map(|((owner, _), _)| typed.bindings.get(*owner).name().to_string())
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
