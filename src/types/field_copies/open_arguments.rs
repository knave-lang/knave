use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub(super) struct OpenArguments {
    found: Vec<Type>,
}

impl OpenArguments {
    pub(super) fn numbered_in(owners: &[Type]) -> Vec<Type> {
        let mut arguments = Self::default();
        (owners.iter())
            .map(|owner| arguments.numbered(owner))
            .collect()
    }

    pub(super) fn are_alike(owner: &Type, other: &Type) -> bool {
        Self::default().numbered(owner) == Self::default().numbered(other)
    }

    fn numbered(&mut self, part: &Type) -> Type {
        match part {
            Type::Var(_) | Type::Generic(_) => {
                Type::Generic(GenericId::of_open_argument(self.position(part)))
            }
            _ => part.map_parts(|inner| self.numbered(inner)),
        }
    }

    fn position(&mut self, argument: &Type) -> usize {
        let known = self.found.iter().position(|found| found == argument);
        known.unwrap_or_else(|| {
            self.found.push(argument.clone());
            self.found.len() - 1
        })
    }
}

#[cfg(test)]
mod tests {
    use super::OpenArguments;
    use crate::core::BindingId;
    use crate::types::{GenericId, Type, TypeVar};

    struct Duo;

    impl Duo {
        fn of(first: Type, second: Type) -> Type {
            Type::Named(BindingId::from_index(0), vec![first, second])
        }

        fn of_generics(first: usize, second: usize) -> Type {
            let [first, second] = [first, second].map(|index| Type::Generic(GenericId::new(index)));
            Self::of(first, second)
        }
    }

    #[test]
    fn owners_that_differ_only_in_the_names_of_their_open_arguments_are_alike() {
        let unsettled = Type::Var(TypeVar::new(3));
        let tied = Duo::of(unsettled.clone(), unsettled);
        assert!(OpenArguments::are_alike(&Duo::of_generics(4, 4), &tied));
        assert!(OpenArguments::are_alike(
            &Duo::of_generics(1, 2),
            &Duo::of_generics(8, 5)
        ));
    }

    #[test]
    fn an_owner_that_ties_its_open_arguments_is_unlike_one_that_does_not() {
        assert!(!OpenArguments::are_alike(
            &Duo::of_generics(1, 1),
            &Duo::of_generics(1, 2)
        ));
    }

    #[test]
    fn two_owners_that_share_an_open_argument_share_its_number() {
        let owners = [Duo::of_generics(6, 7), Duo::of_generics(7, 9)];
        let [first, second, third] =
            [0, 1, 2].map(|position| Type::Generic(GenericId::of_open_argument(position)));
        assert_eq!(
            OpenArguments::numbered_in(&owners),
            [Duo::of(first, second.clone()), Duo::of(second, third)]
        );
    }
}
