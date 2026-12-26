use std::borrow::Borrow;

use rustc_hash::{FxHashMap, FxHashSet};

use super::reader_pool::ReaderPool;
use super::spread_links::{SpreadLinks, SpreadStep};
use crate::core::BindingId;
use crate::types::fields::FieldReader;
use crate::types::function_uses::SitedUse;
use crate::types::generalization::MentionedGenerics;
use crate::types::pinning::InstantiationReport;
use crate::types::ty::{GenericId, Type};
use crate::types::unborrowed::Unborrowed;

type OwnerKey = (BindingId, GenericId);

pub(super) struct ReaderSpread<'r> {
    report: &'r InstantiationReport,
    owners: FxHashSet<OwnerKey>,
    links: SpreadLinks,
}

impl<'r> ReaderSpread<'r> {
    pub(super) fn of(
        report: &'r InstantiationReport,
        readers: &[FieldReader],
        groups: &FxHashMap<BindingId, usize>,
    ) -> Self {
        let mut spread = Self {
            report,
            owners: (readers.iter())
                .map(|reader| (reader.binding, reader.owner))
                .collect(),
            links: SpreadLinks::default(),
        };
        for reader in readers {
            spread.link_reader(reader, ReaderPool::of(reader, groups));
        }
        spread.link_callers();
        spread.link_receivers();
        spread
    }

    pub(super) fn copying(
        &self,
        starts: &FxHashSet<BindingId>,
        blocked: &FxHashSet<BindingId>,
    ) -> FxHashSet<BindingId> {
        let reaching_blocked = self
            .links
            .reversed()
            .functions_from(blocked.iter().copied());
        self.copying_unless_blocked(&(starts - &reaching_blocked))
    }

    pub(super) fn copying_unless_blocked(
        &self,
        starts: &FxHashSet<BindingId>,
    ) -> FxHashSet<BindingId> {
        self.links.functions_from(starts.iter().copied())
    }

    fn link_reader(&mut self, reader: &FieldReader, pool: ReaderPool) {
        let function = SpreadStep::Function(reader.binding);
        let owner = SpreadStep::OwnerFromCaller(reader.binding, reader.owner);
        self.links.link(function, owner);
        self.links.link(function, SpreadStep::Pool(pool));
        self.links.link(SpreadStep::Pool(pool), function);
        for generic in MentionedGenerics::of(&reader.read).into_ids() {
            (self.links).link(function, SpreadStep::ReadToReceiver(generic));
        }
    }

    fn link_callers(&mut self) {
        self.link_each_caller(
            |report, generic| Self::generic_callers(report.passed_types_of(generic)),
            |spread, passed, caller| {
                let from = SpreadStep::OwnerFromCaller(passed.0, passed.1);
                spread.link_owner(
                    from,
                    SpreadStep::OwnerFromCaller(caller.0, caller.1),
                    caller,
                );
            },
        );
    }

    fn link_receivers(&mut self) {
        self.link_each_caller(
            |report, generic| Self::generic_callers(report.sited_uses_of(generic)),
            |spread, passed, caller| {
                let from = SpreadStep::ReadToReceiver(caller.1);
                spread.link_owner(from, SpreadStep::ReadToReceiver(passed.1), passed);
            },
        );
    }

    fn link_each_caller(
        &mut self,
        callers_of: impl Fn(&InstantiationReport, GenericId) -> FxHashSet<OwnerKey>,
        link: impl Fn(&mut Self, OwnerKey, OwnerKey),
    ) {
        let mut pending: Vec<OwnerKey> = self.owners.iter().copied().collect();
        let mut linked = FxHashSet::default();
        while let Some(passed) = pending.pop() {
            if linked.insert(passed) {
                let callers = callers_of(self.report, passed.1);
                for caller in &callers {
                    link(self, passed, *caller);
                }
                pending.extend(callers);
            }
        }
    }

    fn link_owner(&mut self, from: SpreadStep, to: SpreadStep, owner: OwnerKey) {
        self.links.link(from, to);
        if self.owners.contains(&owner) {
            self.links.link(from, SpreadStep::Function(owner.0));
        }
    }

    fn generic_callers<Used: Borrow<Type>>(
        uses: impl Iterator<Item = SitedUse<Used>>,
    ) -> FxHashSet<OwnerKey> {
        uses.filter_map(|(enclosing, used)| match Unborrowed::of(used?.borrow()) {
            Type::Generic(caller) => Some((enclosing, *caller)),
            _ => None,
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::ReaderSpread;
    use crate::types::fields::FieldReaders;
    use crate::types::pinning::InstantiationReport;
    use crate::types::{DefinitionGraph, TypedSource};

    struct CopiedReaders {
        source: TypedSource,
    }

    impl CopiedReaders {
        const MUTUAL: &str = "
            (defn even-age (x left) (if (= left 0) (:age x) (odd-age x (- left 1))))
            (defn odd-age (x left) (println (:age x)) (even-age x left))";

        fn called_by_main(definitions: &str, reader: &str) -> Self {
            let source = format!(
                "(defstruct cat :age int)
                 (defstruct drone :age u8)
                 {definitions}
                 (defn main ()
                   (println ({reader} (->cat 1)))
                   (println ({reader} (->drone 1))))"
            );
            Self {
                source: TypedSource::expand(&source),
            }
        }

        fn chain(depth: usize, calls: usize) -> Self {
            let levels: String = (1..=depth)
                .map(|level| {
                    let call = format!("(println (level-{} x))", level - 1);
                    format!("(defn level-{level} (x) {} 1)", call.repeat(calls))
                })
                .collect();
            let definitions = format!("(defn level-0 (x) (:age x)) {levels}");
            Self::called_by_main(&definitions, &format!("level-{depth}"))
        }

        fn recursive_group() -> Self {
            let definitions = format!("{} (defn first-age (x) (even-age x 2))", Self::MUTUAL);
            Self::called_by_main(&definitions, "first-age")
        }

        fn reader_count(&self) -> usize {
            FieldReaders::of(&self.source.typed()).len()
        }

        fn link_count(&self) -> usize {
            self.with_spread(|spread| spread.links.count())
        }

        fn spreads(&self, start: &str, reached: &[&str]) -> bool {
            let start = FxHashSet::from_iter([self.source.binding_named(start)]);
            let reached: FxHashSet<_> = (reached.iter())
                .map(|name| self.source.binding_named(name))
                .collect();
            self.with_spread(|spread| spread.copying(&start, &FxHashSet::default())) == reached
        }

        fn with_spread<Found>(&self, find: impl Fn(&ReaderSpread) -> Found) -> Found {
            let graph = DefinitionGraph::of(self.source.program());
            let typed = self.source.check(&graph);
            let report = InstantiationReport::of(self.source.program(), &graph, &typed);
            let readers = FieldReaders::of(&typed);
            find(&ReaderSpread::of(
                &report,
                &readers,
                &graph.component_indexes(),
            ))
        }
    }

    #[test]
    fn a_copied_reader_spreads_to_every_level_of_its_callers() {
        let levels = ["level-0", "level-1", "level-2", "level-3"];
        assert!(CopiedReaders::chain(3, 2).spreads("level-0", &levels));
    }

    #[test]
    fn a_copied_reader_spreads_to_its_recursive_group() {
        assert!(
            CopiedReaders::recursive_group()
                .spreads("odd-age", &["odd-age", "even-age", "first-age"])
        );
    }

    #[test]
    fn each_function_reads_a_field_once_however_often_it_calls_a_reader() {
        assert_eq!(CopiedReaders::chain(4, 6).reader_count(), 5);
    }

    #[test]
    fn repeated_calls_add_no_link() {
        assert_eq!(
            CopiedReaders::chain(4, 6).link_count(),
            CopiedReaders::chain(4, 1).link_count()
        );
    }

    #[test]
    fn each_level_of_calls_adds_as_many_links_as_the_level_before() {
        let [four, eight, twelve] =
            [4, 8, 12].map(|depth| CopiedReaders::chain(depth, 2).link_count());
        assert_eq!(twelve - eight, eight - four);
    }
}
