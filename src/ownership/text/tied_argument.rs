use rustc_hash::FxHashSet;

use crate::core::{BindingId, PrimitiveType};
use crate::types::{Borrow, GenericId, Type, TypedArgument, TypedExprKind, TypedLeaf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TiedArgument {
    Viewed,
    View,
    Lent(Type),
    Owned,
    Untied,
}

impl TiedArgument {
    const VIEW_LAYERS: usize = 1;

    pub fn of(
        argument: &TypedArgument,
        (declared, generic): (&Type, GenericId),
        viewed: &FxHashSet<BindingId>,
    ) -> Self {
        if Self::reads_viewed(argument, viewed) {
            return Self::Viewed;
        }
        let value = &argument.value.ty;
        match declared {
            whole if Self::is_whole(whole, generic) => Self::whole(value, argument.borrow),
            Type::Named(_, declared_arguments) => {
                Self::wrapped(value, Self::position_of(declared_arguments, generic))
            }
            _ => Self::Untied,
        }
    }

    pub fn is_whole(declared: &Type, generic: GenericId) -> bool {
        match declared {
            Type::Ref(_, inner) => **inner == Type::Generic(generic),
            whole => *whole == Type::Generic(generic),
        }
    }

    pub fn viewed_layers(&self, argument: &TypedArgument) -> Option<usize> {
        match self {
            Self::Lent(_) => Some(Self::VIEW_LAYERS),
            Self::Viewed | Self::View => {
                TextLayers::of(&argument.value.ty).map(|(_, layers)| layers)
            }
            Self::Owned | Self::Untied => None,
        }
    }

    fn reads_viewed(argument: &TypedArgument, viewed: &FxHashSet<BindingId>) -> bool {
        matches!(argument.value.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding)) if viewed.contains(&binding))
    }

    fn position_of(declared_arguments: &[Type], generic: GenericId) -> Option<usize> {
        let generic = Type::Generic(generic);
        let mut positions = (declared_arguments.iter().enumerate())
            .filter(|(_, declared)| **declared == generic)
            .map(|(position, _)| position);
        let first = positions.next()?;
        positions.next().is_none().then_some(first)
    }

    fn whole(value: &Type, borrow: Borrow) -> Self {
        match (Self::classified(value, value), borrow) {
            (Self::Owned, Borrow::Shared) => Self::Lent(Type::shared(value.clone())),
            (classified, _) => classified,
        }
    }

    fn wrapped(value: &Type, position: Option<usize>) -> Self {
        match (value, position) {
            (Type::Named(_, arguments), Some(position)) => arguments
                .get(position)
                .map_or(Self::Untied, |text| Self::classified(text, value)),
            _ => Self::Untied,
        }
    }

    fn classified(text: &Type, value: &Type) -> Self {
        match TextLayers::of(text) {
            Some((PrimitiveType::String, 0)) => Self::Owned,
            Some((PrimitiveType::String, _)) => Self::Lent(value.clone()),
            Some(_) => Self::View,
            None => Self::Untied,
        }
    }
}

struct TextLayers;

impl TextLayers {
    fn of(ty: &Type) -> Option<(PrimitiveType, usize)> {
        match ty {
            Type::Primitive(text @ (PrimitiveType::String | PrimitiveType::Str)) => {
                Some((*text, 0))
            }
            Type::Ref(_, inner) => Self::of(inner).map(|(text, layers)| (text, layers + 1)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::TiedArgument;
    use crate::core::{BindingId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::{
        Borrow, GenericId, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    };

    struct Arguments;

    impl Arguments {
        const VIEWED: BindingId = BindingId::from_index(0);
        const OTHER: BindingId = BindingId::from_index(1);
        const WRAPPER: BindingId = BindingId::from_index(2);

        fn generic() -> GenericId {
            GenericId::new(0)
        }

        fn read(binding: BindingId, ty: Type) -> TypedArgument {
            TypedArgument {
                value: TypedExpr {
                    kind: TypedExprKind::Leaf(TypedLeaf::Local(binding)),
                    ty,
                    span: Span::new(SourceId::new(0), 0..0),
                },
                borrow: Borrow::None,
            }
        }

        fn owned() -> Type {
            Type::Primitive(PrimitiveType::String)
        }

        fn lent() -> Type {
            Type::shared(Self::owned())
        }

        fn wrapped(arguments: Vec<Type>) -> Type {
            Type::Named(Self::WRAPPER, arguments)
        }

        fn tied(declared: &Type, value: Type) -> TiedArgument {
            let viewed = FxHashSet::from_iter([Self::VIEWED]);
            let argument = Self::read(Self::OTHER, value);
            TiedArgument::of(&argument, (declared, Self::generic()), &viewed)
        }
    }

    #[test]
    fn a_read_of_a_viewed_parameter_is_viewed() {
        let viewed = FxHashSet::from_iter([Arguments::VIEWED]);
        let argument = Arguments::read(Arguments::VIEWED, Arguments::lent());
        let declared = Type::Generic(Arguments::generic());
        let tied = TiedArgument::of(&argument, (&declared, Arguments::generic()), &viewed);
        assert_eq!(tied, TiedArgument::Viewed);
    }

    #[test]
    fn a_whole_argument_is_classed_by_its_text() {
        let declared = Type::shared(Type::Generic(Arguments::generic()));
        let lent = Arguments::tied(&declared, Arguments::lent());
        let owned = Arguments::tied(&declared, Arguments::owned());
        let view = Arguments::tied(&declared, Type::str_ref());
        let number = Arguments::tied(&declared, Type::Primitive(PrimitiveType::I64));
        assert_eq!(lent, TiedArgument::Lent(Arguments::lent()));
        assert_eq!(owned, TiedArgument::Owned);
        assert_eq!(view, TiedArgument::View);
        assert_eq!(number, TiedArgument::Untied);
    }

    #[test]
    fn a_wrapped_argument_is_classed_by_its_payload() {
        let declared = Arguments::wrapped(vec![Type::Generic(Arguments::generic())]);
        let value = Arguments::wrapped(vec![Arguments::lent()]);
        let lent = Arguments::tied(&declared, value.clone());
        let unwrapped = Arguments::tied(&declared, Arguments::lent());
        assert_eq!(lent, TiedArgument::Lent(value));
        assert_eq!(unwrapped, TiedArgument::Untied);
    }

    #[test]
    fn a_generic_twice_in_one_wrapper_is_untied() {
        let generic = Type::Generic(Arguments::generic());
        let declared = Arguments::wrapped(vec![generic.clone(), generic]);
        let value = Arguments::wrapped(vec![Arguments::lent(), Arguments::lent()]);
        assert_eq!(Arguments::tied(&declared, value), TiedArgument::Untied);
    }

    #[test]
    fn a_generic_inside_a_function_is_untied() {
        let generic = Type::Generic(Arguments::generic());
        let declared = Type::Function(
            crate::core::ClosureKind::Fn,
            vec![generic],
            Box::new(Type::unit()),
        );
        assert_eq!(
            Arguments::tied(&declared, Arguments::lent()),
            TiedArgument::Untied
        );
    }

    #[test]
    fn a_view_node_leaves_one_layer_and_a_held_argument_none() {
        let lent = Arguments::read(Arguments::OTHER, Arguments::lent());
        let twice = Arguments::read(Arguments::OTHER, Type::shared(Type::str_ref()));
        assert_eq!(
            TiedArgument::Lent(Arguments::lent()).viewed_layers(&twice),
            Some(1)
        );
        assert_eq!(TiedArgument::View.viewed_layers(&twice), Some(2));
        assert_eq!(TiedArgument::Viewed.viewed_layers(&lent), Some(1));
        assert_eq!(TiedArgument::Owned.viewed_layers(&lent), None);
        assert_eq!(TiedArgument::Untied.viewed_layers(&lent), None);
    }
}
