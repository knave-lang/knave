use rustc_hash::FxHashSet;

use crate::types::fields::FieldReader;
use crate::types::schemes::MentionedGenerics;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct ReadGenerics {
    ids: FxHashSet<GenericId>,
}

impl ReadGenerics {
    pub(in crate::types::field_copies) fn of(readers: &[FieldReader]) -> Self {
        (readers.iter())
            .flat_map(|reader| MentionedGenerics::of(&reader.read).into_ids())
            .collect()
    }

    pub(in crate::types) fn read_from_another_owner(readers: &[FieldReader]) -> Self {
        let from_another_owner = readers.iter().flat_map(|reader| {
            let read = MentionedGenerics::of(&reader.read).into_ids().into_iter();
            read.filter(|generic| *generic != reader.owner)
        });
        from_another_owner.collect()
    }

    pub(in crate::types::field_copies) fn remove_reads_of(
        &mut self,
        readers: &[&FieldReader],
    ) -> bool {
        let known = self.ids.len();
        for reader in readers {
            for generic in MentionedGenerics::of(&reader.read).into_ids() {
                self.ids.remove(&generic);
            }
        }
        self.ids.len() < known
    }

    pub(in crate::types) fn contain(&self, generic: GenericId) -> bool {
        self.ids.contains(&generic)
    }

    pub(in crate::types::field_copies) fn fill_a_struct_passed_to(&self, function: &Type) -> bool {
        match function {
            Type::Function(_, parameters, _) => {
                parameters.iter().any(|passed| self.fill_a_part_of(passed))
            }
            _ => false,
        }
    }

    fn fill_a_part_of(&self, passed: &Type) -> bool {
        let is_read =
            |part: &&Type| matches!(part, Type::Generic(generic) if self.contain(*generic));
        let parts = passed.parts();
        let is_filled = matches!(passed, Type::Named(..)) && parts.iter().any(is_read);
        is_filled || parts.into_iter().any(|part| self.fill_a_part_of(part))
    }

    pub(in crate::types::field_copies) fn leave_open(&self, argument: &Type) -> bool {
        let mut mentioned = MentionedGenerics::of(argument).into_ids().into_iter();
        argument.has_vars() || mentioned.any(|generic| self.contain(generic))
    }
}

impl FromIterator<GenericId> for ReadGenerics {
    fn from_iter<I: IntoIterator<Item = GenericId>>(ids: I) -> Self {
        Self {
            ids: ids.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ReadGenerics;
    use crate::core::{BindingId, ClosureKind};
    use crate::types::{GenericId, Type, TypeVar};

    struct Reads;

    impl Reads {
        fn first() -> ReadGenerics {
            ReadGenerics::from_iter([GenericId::new(0)])
        }

        fn read() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn unread() -> Type {
            Type::Generic(GenericId::new(1))
        }

        fn boxed(argument: Type) -> Type {
            Type::Named(BindingId::from_index(0), vec![argument])
        }

        fn fill(passed: Type) -> bool {
            let function = Type::Function(ClosureKind::Fn, vec![passed], Type::unit().into());
            Self::first().fill_a_struct_passed_to(&function)
        }
    }

    #[test]
    fn a_read_fills_a_struct_that_holds_it() {
        assert!(Reads::fill(Reads::boxed(Reads::read())));
        assert!(!Reads::fill(Reads::boxed(Reads::unread())));
    }

    #[test]
    fn a_read_fills_a_struct_inside_another_type() {
        assert!(Reads::fill(Type::shared(Reads::boxed(Reads::read()))));
        assert!(Reads::fill(Reads::boxed(Reads::boxed(Reads::read()))));
    }

    #[test]
    fn a_read_passed_without_a_struct_fills_none() {
        assert!(!Reads::fill(Reads::read()));
        assert!(!Reads::fill(Type::shared(Reads::read())));
    }

    #[test]
    fn a_read_or_an_unsettled_type_leaves_an_argument_open() {
        let reads = Reads::first();
        assert!(reads.leave_open(&Type::shared(Reads::read())));
        assert!(reads.leave_open(&Type::Var(TypeVar::new(0))));
        assert!(!reads.leave_open(&Reads::unread()));
    }
}
