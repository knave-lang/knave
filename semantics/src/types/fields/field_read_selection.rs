use crate::types::inferred_at::InferredAt;
use crate::types::obligations::Selection;
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, Type};
use crate::types::unborrowed::Unborrowed;
use crate::types::unifier::Unifier;

pub(in crate::types) struct FieldReadSelection<'u> {
    unifier: &'u Unifier,
}

impl<'u> FieldReadSelection<'u> {
    pub(in crate::types) fn new(unifier: &'u Unifier) -> Self {
        Self { unifier }
    }

    pub(in crate::types) fn select(
        &self,
        traits: &TraitTable,
        bound: &Bound,
        implementor: &Type,
    ) -> Selection {
        match Self::open_selection(traits, bound, implementor) {
            Selection::Implemented {
                requirements,
                argument: Some(read),
            } => match self.met_read(read, bound) {
                Some(argument) => Selection::Implemented {
                    requirements,
                    argument: Some(argument),
                },
                None => Selection::Missing,
            },
            other => other,
        }
    }

    pub(in crate::types) fn open_selection(
        traits: &TraitTable,
        bound: &Bound,
        implementor: &Type,
    ) -> Selection {
        let open = Bound {
            argument: None,
            ..bound.clone()
        };
        traits
            .rows(bound.binding)
            .select(&open, Unborrowed::of(implementor))
    }

    pub(in crate::types) fn owner<'t>(
        traits: &TraitTable,
        bound: &Bound,
        implementor: &'t Type,
    ) -> &'t Type {
        if Self::reads_field(traits, bound) {
            Unborrowed::of(implementor)
        } else {
            implementor
        }
    }

    fn met_read(&self, read: Type, bound: &Bound) -> Option<Type> {
        let Some(expected) = bound
            .argument
            .as_ref()
            .map(|argument| self.unifier.substitution().resolve(argument))
        else {
            return Some(read);
        };
        if expected == read || expected.has_vars() {
            return Some(read);
        }
        InferredAt::of(&bound.origins)
            .waits_to_settle()
            .then_some(expected)
    }

    pub(in crate::types) fn waits_for_open_read(traits: &TraitTable, bound: &Bound) -> bool {
        let open = (bound.argument.as_ref()).is_some_and(Type::has_vars);
        let inferred = InferredAt::of(&bound.origins);
        let checked_later = !inferred.is_inferred() || inferred.waits_to_settle();
        Self::reads_field(traits, bound) && open && checked_later
    }

    pub(in crate::types) fn reads_field(traits: &TraitTable, bound: &Bound) -> bool {
        (traits.get(bound.binding)).is_some_and(|known| known.reads_field)
    }
}
