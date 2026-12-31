use rustc_hash::{FxHashMap, FxHashSet};

use super::inferred_at::InferredAt;
use super::inferred_read::{InferredRead, ReadStage};
use super::link_sources::LinkSources;
use super::ty::TypeVar;
use super::type_variables::TypeVariables;
use super::unifier::Unifier;
use crate::source::Span;

#[derive(Default)]
struct LinkedVariable {
    neighbors: Vec<TypeVar>,
    reads: Vec<Span>,
}

#[derive(Default)]
pub(super) struct BoundLinks {
    linked: FxHashMap<TypeVar, LinkedVariable>,
}

impl BoundLinks {
    pub(super) fn of(unifier: &Unifier) -> Self {
        let variables = TypeVariables::new(unifier);
        let mut links = Self::default();
        for (implementor, bound) in unifier.variable_bounds() {
            if let Some(argument) = &bound.argument {
                let reads: Vec<Span> = (InferredAt::of(&bound.origins).reads())
                    .filter(|read| read.stage() != ReadStage::Settled)
                    .map(InferredRead::read)
                    .collect();
                links.link(&variables.free_in_each([&implementor, argument]), &reads);
            }
        }
        for sides in unifier.open_equalities() {
            links.link_without_reads(&variables.free_in_each(sides));
        }
        links
    }

    pub(super) fn link_without_reads(&mut self, variables: &FxHashSet<TypeVar>) {
        self.link(variables, &[]);
    }

    pub(super) fn reads_of(&self, vars: &[TypeVar]) -> Vec<Span> {
        let reached = self.reached_from(vars.to_vec());
        let linked = reached.iter().filter_map(|var| self.linked.get(var));
        linked.flat_map(|linked| &linked.reads).copied().collect()
    }

    pub(super) fn reached_from(&self, vars: Vec<TypeVar>) -> FxHashSet<TypeVar> {
        let mut reached = FxHashSet::default();
        let mut pending = vars;
        while let Some(var) = pending.pop() {
            if reached.insert(var)
                && let Some(linked) = self.linked.get(&var)
            {
                pending.extend(&linked.neighbors);
            }
        }
        reached
    }

    fn link(&mut self, tied: &FxHashSet<TypeVar>, reads: &[Span]) {
        for var in tied {
            let linked = self.linked.entry(*var).or_default();
            linked.neighbors.extend(tied);
            linked.reads.extend(reads);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BoundLinks;
    use crate::core::{BindingId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::bounds::BoundOrigin;
    use crate::types::inferred_read::InferredRead;
    use crate::types::unifier::Unifier;
    use crate::types::{Bound, Type, TypeVar};

    #[derive(Default)]
    struct LinkedReads {
        unifier: Unifier,
    }

    impl LinkedReads {
        const HAS_NAME: BindingId = BindingId::from_index(0);
        const CONTAINS: BindingId = BindingId::from_index(1);

        fn read() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }

        fn var(&mut self) -> TypeVar {
            let Type::Var(var) = self.unifier.variables().fresh() else {
                unreachable!("a fresh type is a variable");
            };
            var
        }

        fn read_of(&mut self, owner: TypeVar) -> TypeVar {
            self.read_from(owner, InferredRead::open(Self::read()).generalized())
        }

        fn read_from(&mut self, owner: TypeVar, origin: InferredRead) -> TypeVar {
            let read = self.var();
            let mut bound = Bound::with_argument(Self::HAS_NAME, Type::Var(read));
            bound.origins.add(BoundOrigin::InferredRead(origin));
            self.unifier.variables().state_mut(owner).bounds.add(bound);
            read
        }

        fn contains(&mut self, implementor: TypeVar, item: TypeVar) {
            let bound = Bound::with_argument(Self::CONTAINS, Type::Var(item));
            self.unifier
                .variables()
                .state_mut(implementor)
                .bounds
                .add(bound);
        }

        fn reaches(&self, from: TypeVar, to: TypeVar) -> bool {
            BoundLinks::of(&self.unifier)
                .reached_from(vec![from])
                .contains(&to)
        }

        fn reads_of(&self, var: TypeVar) -> Vec<Span> {
            let mut reads = BoundLinks::of(&self.unifier).reads_of(&[var]);
            reads.dedup();
            reads
        }
    }

    #[test]
    fn a_read_links_to_the_type_it_gives() {
        let mut linked = LinkedReads::default();
        let owner = linked.var();
        let read = linked.read_of(owner);
        assert_eq!(linked.reads_of(read), [LinkedReads::read()]);
    }

    #[test]
    fn a_settled_read_links_to_no_type() {
        let mut linked = LinkedReads::default();
        let owner = linked.var();
        let read = linked.read_from(owner, InferredRead::settled(LinkedReads::read()));
        assert!(linked.reads_of(read).is_empty());
    }

    #[test]
    fn a_read_stays_linked_after_its_owner_is_fixed() {
        let mut linked = LinkedReads::default();
        let owner = linked.var();
        let read = linked.read_of(owner);
        (linked.unifier)
            .variables()
            .state_mut(owner)
            .link
            .bind(Type::Primitive(PrimitiveType::I64));
        assert_eq!(linked.reads_of(read), [LinkedReads::read()]);
    }

    #[test]
    fn a_read_links_to_a_type_that_another_bound_ties_to_it() {
        let mut linked = LinkedReads::default();
        let (owner, item) = (linked.var(), linked.var());
        let read = linked.read_of(owner);
        linked.contains(read, item);
        assert_eq!(linked.reads_of(item), [LinkedReads::read()]);
    }

    #[test]
    fn a_read_does_not_link_to_an_unrelated_type() {
        let mut linked = LinkedReads::default();
        let (owner, unrelated, item) = (linked.var(), linked.var(), linked.var());
        linked.read_of(owner);
        linked.contains(unrelated, item);
        assert!(linked.reads_of(unrelated).is_empty());
    }

    #[test]
    fn a_type_reaches_itself_without_a_bound() {
        let mut linked = LinkedReads::default();
        let alone = linked.var();
        assert!(linked.reaches(alone, alone));
    }

    #[test]
    fn a_chain_of_bounds_reaches_from_the_first_type_to_the_last() {
        let mut linked = LinkedReads::default();
        let (owner, item, last) = (linked.var(), linked.var(), linked.var());
        linked.contains(owner, item);
        linked.contains(item, last);
        assert!(linked.reaches(owner, last));
    }

    #[test]
    fn a_bound_reaches_from_an_open_part_of_the_type_that_fixed_its_variable() {
        let mut linked = LinkedReads::default();
        let (part, owner, item) = (linked.var(), linked.var(), linked.var());
        linked.contains(owner, item);
        (linked.unifier)
            .variables()
            .state_mut(owner)
            .link
            .bind(Type::shared(Type::Var(part)));
        assert!(linked.reaches(part, item));
    }

    #[test]
    fn a_type_does_not_reach_an_unrelated_type() {
        let mut linked = LinkedReads::default();
        let (owner, item, unrelated) = (linked.var(), linked.var(), linked.var());
        linked.contains(owner, item);
        assert!(!linked.reaches(owner, unrelated));
    }
}
