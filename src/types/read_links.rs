use rustc_hash::{FxHashMap, FxHashSet};

use super::bounded_variables::BoundedVariables;
use super::inferred_at::InferredAt;
use super::ty::{Bound, Type, TypeVar};
use super::type_variables::TypeVariables;
use super::unifier::Unifier;
use crate::source::Span;

#[derive(Default)]
struct LinkedVariable {
    neighbors: Vec<TypeVar>,
    reads: Vec<Span>,
}

#[derive(Default)]
pub(super) struct ReadLinks {
    linked: FxHashMap<TypeVar, LinkedVariable>,
}

impl ReadLinks {
    pub(super) fn of(unifier: &Unifier) -> Self {
        let variables = TypeVariables::new(unifier);
        let mut links = Self::default();
        for var in unifier.bounded_variables() {
            let implementor = variables.free_in(&Type::Var(var));
            for bound in unifier.bounds(var) {
                links.link(&implementor, bound, variables);
            }
        }
        links
    }

    pub(super) fn reads_of(&self, vars: &[TypeVar]) -> Vec<Span> {
        let mut reads = Vec::new();
        let mut reached = FxHashSet::default();
        let mut pending = vars.to_vec();
        while let Some(var) = pending.pop() {
            if let Some(linked) = self.linked.get(&var)
                && reached.insert(var)
            {
                reads.extend(&linked.reads);
                pending.extend(&linked.neighbors);
            }
        }
        reads
    }

    fn link(&mut self, implementor: &[TypeVar], bound: &Bound, variables: TypeVariables) {
        let Some(argument) = &bound.argument else {
            return;
        };
        let mut open = implementor.to_vec();
        open.extend(variables.free_in(argument));
        let reads: Vec<Span> = InferredAt::of(&bound.origins).unsettled_spans().collect();
        for var in &open {
            let linked = self.linked.entry(*var).or_default();
            linked.neighbors.extend(&open);
            linked.reads.extend(&reads);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ReadLinks;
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
            let Type::Var(var) = self.unifier.fresh() else {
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
            self.unifier.add_bound(owner, bound);
            read
        }

        fn contains(&mut self, implementor: TypeVar, item: TypeVar) {
            let bound = Bound::with_argument(Self::CONTAINS, Type::Var(item));
            self.unifier.add_bound(implementor, bound);
        }

        fn reads_of(&self, var: TypeVar) -> Vec<Span> {
            let mut reads = ReadLinks::of(&self.unifier).reads_of(&[var]);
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
        (linked.unifier).bind(owner, Type::Primitive(PrimitiveType::I64));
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
}
