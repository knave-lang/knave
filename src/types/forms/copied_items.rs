use super::IteratedArgumentTyping;
use crate::types::TypeVar;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::collection_kind::CollectionKind;
use crate::types::ty::Type;

pub(in crate::types) struct CopiedItems<'a> {
    expected: &'a Type,
    site: &'a ArgumentSite<'a>,
}

impl<'a> CopiedItems<'a> {
    pub(in crate::types) fn new(expected: &'a Type, site: &'a ArgumentSite<'a>) -> Self {
        Self { expected, site }
    }

    pub(in crate::types) fn are_expected<C: IteratedArgumentTyping>(
        &self,
        context: &C,
        element: &Type,
    ) -> bool {
        let Type::Named(_, arguments) = self.expected else {
            return false;
        };
        let [item] = arguments.as_slice() else {
            return false;
        };
        match context.shallow(item) {
            Type::Var(var) => {
                Self::stands_for_copy_values(context, var)
                    || (self.are_stored(context, var) && Self::is_copy(context, element))
            }
            Type::Ref(..) if Self::is_open(context, element) => false,
            item => Self::shared_type(context, element, &item)
                .is_some_and(|shared| Self::is_copy(context, &shared)),
        }
    }

    fn stands_for_copy_values<C: IteratedArgumentTyping>(context: &C, var: TypeVar) -> bool {
        context.literal_kind(var).is_some() || context.allows_only_copy_values(var)
    }

    fn are_stored<C: IteratedArgumentTyping>(&self, context: &C, item: TypeVar) -> bool {
        let Some(callee) = self.site.callee else {
            return false;
        };
        let callee_type = context.resolve(&callee.ty);
        let mut parameters = callee_type
            .parameters()
            .unwrap_or_default()
            .iter()
            .enumerate();
        parameters.any(|(position, parameter)| match parameter {
            Type::Mut(_, changed) => Self::is_vector_of(context, changed, item),
            inferred => {
                context.changes_argument_at(callee, position)
                    && Self::is_vector_of(context, inferred, item)
            }
        })
    }

    fn is_vector_of<C: IteratedArgumentTyping>(context: &C, changed: &Type, item: TypeVar) -> bool {
        context.collection_of(changed).is_some_and(|collection| {
            collection.kind() == CollectionKind::Vector && *collection.value() == Type::Var(item)
        })
    }

    fn is_open<C: IteratedArgumentTyping>(context: &C, element: &Type) -> bool {
        matches!(context.shallow(element), Type::Var(_))
    }

    fn is_copy<C: IteratedArgumentTyping>(context: &C, item: &Type) -> bool {
        let item = Self::with_literal_defaults(context, item);
        context.is_copy(&item.without_written_lifetimes())
    }

    fn with_literal_defaults<C: IteratedArgumentTyping>(context: &C, ty: &Type) -> Type {
        match context.shallow(ty) {
            Type::Var(var) => context
                .literal_kind(var)
                .map_or(Type::Var(var), |kind| Type::Primitive(kind.default_type())),
            Type::Named(binding, arguments) => {
                let defaulted = arguments
                    .iter()
                    .map(|argument| Self::with_literal_defaults(context, argument));
                Type::Named(binding, defaulted.collect())
            }
            other => context.resolve(&other),
        }
    }

    fn shared_type<C: IteratedArgumentTyping>(
        context: &C,
        element: &Type,
        item: &Type,
    ) -> Option<Type> {
        match (context.shallow(element), context.shallow(item)) {
            (Type::Var(open), other) | (other, Type::Var(open)) => {
                Self::type_of_open_part(context, open, other)
            }
            (Type::Named(element, element_arguments), Type::Named(item, item_arguments))
                if element == item =>
            {
                let arguments: Option<Vec<Type>> = element_arguments
                    .iter()
                    .zip(&item_arguments)
                    .map(|(element, item)| Self::shared_type(context, element, item))
                    .collect();
                arguments.map(|arguments| Type::Named(item, arguments))
            }
            (element, item) => {
                let item = context.resolve(&item).without_written_lifetimes();
                (context.resolve(&element).without_written_lifetimes() == item).then_some(item)
            }
        }
    }

    fn type_of_open_part<C: IteratedArgumentTyping>(
        context: &C,
        open: TypeVar,
        other: Type,
    ) -> Option<Type> {
        let Some(kind) = context.literal_kind(open) else {
            return Some(other);
        };
        match other {
            Type::Var(_) => Some(Type::Primitive(kind.default_type())),
            Type::Primitive(primitive) if kind.accepts(primitive) => Some(other),
            _ => None,
        }
    }
}
