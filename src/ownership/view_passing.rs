use rustc_hash::FxHashSet;

use crate::types::{GenericId, HeldGenerics, HeldViewBorrow, PassedReference, Type, TypedArgument};

#[derive(Default)]
pub(super) struct ViewPassing {
    passed: FxHashSet<PassedToGeneric>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct PassedToGeneric {
    generic: GenericId,
    referent: Type,
}

impl PassedToGeneric {
    pub(super) fn of(passed: &PassedReference<'_>) -> Option<Self> {
        let Type::Generic(generic) = *passed.parameter else {
            return None;
        };
        Some(Self {
            generic,
            referent: passed.referent.clone(),
        })
    }

    fn needs_borrow(&self, held: &HeldGenerics) -> bool {
        let referent_held =
            matches!(self.referent, Type::Generic(referent) if held.holds(referent));
        held.holds(self.generic) && !referent_held
    }
}

impl ViewPassing {
    pub(super) fn note(&mut self, param: &Type, argument: &TypedArgument) {
        let passed = HeldViewBorrow::passed_reference(param, argument);
        if let Some(passed) = passed.as_ref().and_then(PassedToGeneric::of) {
            self.passed.insert(passed);
        }
    }

    pub(super) fn passed_any(&self) -> bool {
        !self.passed.is_empty()
    }

    pub(super) fn to_borrow(
        &self,
        views: &HeldViewBorrow<'_>,
        held: &HeldGenerics,
    ) -> FxHashSet<PassedToGeneric> {
        (self.passed.iter())
            .filter(|passed| views.may_be_unsized(&passed.referent) && passed.needs_borrow(held))
            .cloned()
            .collect()
    }
}
