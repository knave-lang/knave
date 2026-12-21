use super::tied_argument::TiedArgument;
use super::tied_call::TiedCall;
use super::tied_parameter::TiedParameter;
use crate::types::{Borrow, GenericId};

pub struct GroupBorrows<'b> {
    members: &'b [(usize, TiedArgument)],
    call: TiedCall<'b>,
    passed_as_they_are: bool,
}

impl<'b> GroupBorrows<'b> {
    pub fn new(
        members: &'b [(usize, TiedArgument)],
        call: TiedCall<'b>,
        generic: GenericId,
    ) -> Self {
        Self {
            members,
            call,
            passed_as_they_are: Self::layers_agree(members, call, generic),
        }
    }

    fn layers_agree(
        members: &[(usize, TiedArgument)],
        call: TiedCall<'_>,
        generic: GenericId,
    ) -> bool {
        let mut layers = members.iter().map(|(position, member)| {
            TiedParameter {
                declared: &call.declared[*position],
                generic,
            }
            .is_whole()
            .then(|| member.viewed_layers(&call.arguments[*position]))
            .flatten()
        });
        let Some(Some(first)) = layers.next() else {
            return false;
        };
        layers.all(|other| other == Some(first))
    }

    pub fn of(&self, position: usize) -> Borrow {
        if self.passed_as_they_are {
            return Borrow::None;
        }
        (self.members.iter())
            .filter(|(_, member)| *member == TiedArgument::Viewed)
            .find(|(viewed, _)| self.call.declared[*viewed] == self.call.declared[position])
            .map_or(Borrow::None, |(viewed, _)| {
                self.call.arguments[*viewed].borrow
            })
    }

    pub fn passed(&self) -> Vec<usize> {
        if !self.passed_as_they_are {
            return Vec::new();
        }
        (self.members.iter())
            .filter(|(_, member)| !matches!(member, TiedArgument::Lent(_)))
            .map(|(position, _)| *position)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::GroupBorrows;
    use crate::core::{BindingId, PrimitiveType};
    use crate::ownership::text::tied_argument::TiedArgument;
    use crate::ownership::text::tied_call::TiedCall;
    use crate::source::{SourceId, Span};
    use crate::types::{
        Borrow, GenericId, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    };

    struct Group;

    impl Group {
        const VIEWED_BORROW: Borrow = Borrow::Deref(1);

        fn generic() -> GenericId {
            GenericId::new(0)
        }

        fn lent() -> Type {
            Type::shared(Type::Primitive(PrimitiveType::String))
        }

        fn argument(ty: Type, borrow: Borrow) -> TypedArgument {
            TypedArgument {
                value: TypedExpr {
                    kind: TypedExprKind::Leaf(TypedLeaf::Local(BindingId::from_index(0))),
                    ty,
                    span: Span::new(SourceId::new(0), 0..0),
                },
                borrow,
            }
        }

        fn members() -> Vec<(usize, TiedArgument)> {
            vec![
                (0, TiedArgument::Viewed),
                (1, TiedArgument::Lent(Self::lent())),
            ]
        }
    }

    #[test]
    fn a_group_whose_layers_agree_passes_each_argument_as_it_is() {
        let members = Group::members();
        let arguments = [
            Group::argument(Group::lent(), Group::VIEWED_BORROW),
            Group::argument(Group::lent(), Borrow::None),
        ];
        let declared = [
            Type::Generic(Group::generic()),
            Type::Generic(Group::generic()),
        ];
        let call = TiedCall {
            arguments: &arguments,
            declared: &declared,
        };
        let borrows = GroupBorrows::new(&members, call, Group::generic());
        assert_eq!(borrows.of(1), Borrow::None);
        assert_eq!(borrows.passed(), vec![0]);
    }

    #[test]
    fn a_group_whose_layers_differ_borrows_a_view_as_its_viewed_parameter_is_borrowed() {
        let members = Group::members();
        let arguments = [
            Group::argument(Type::shared(Group::lent()), Group::VIEWED_BORROW),
            Group::argument(Group::lent(), Borrow::None),
        ];
        let declared = [
            Type::Generic(Group::generic()),
            Type::Generic(Group::generic()),
        ];
        let call = TiedCall {
            arguments: &arguments,
            declared: &declared,
        };
        let borrows = GroupBorrows::new(&members, call, Group::generic());
        assert_eq!(borrows.of(1), Group::VIEWED_BORROW);
        assert!(borrows.passed().is_empty());
    }
}
