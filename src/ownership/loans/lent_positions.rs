use rustc_hash::FxHashMap;

use super::lent_lifetimes::LentLifetimes;
use super::loan_shape::LoanShape;
use super::reference_loan::ReferenceLoan;
use crate::types::{GenericId, Lifetime};

pub struct LentPositions {
    lifetimes: LentLifetimes,
    elided: Lifetime,
    generics: FxHashMap<GenericId, LoanShape>,
}

impl LentPositions {
    pub fn of_lifetimes(lifetimes: LentLifetimes, elided: Lifetime) -> Self {
        Self {
            lifetimes,
            elided,
            generics: FxHashMap::default(),
        }
    }

    pub fn of_generic(generic: GenericId, shape: LoanShape) -> Self {
        Self::of_lifetimes(LentLifetimes::None, Lifetime::Elided).with_generics([(generic, shape)])
    }

    pub fn with_generics(self, generics: impl IntoIterator<Item = (GenericId, LoanShape)>) -> Self {
        Self {
            generics: generics.into_iter().collect(),
            ..self
        }
    }

    pub fn reference(&self, lifetime: Lifetime) -> ReferenceLoan {
        if self.lifetimes.include(lifetime.or_elided(self.elided)) {
            ReferenceLoan::Lent
        } else {
            ReferenceLoan::Free
        }
    }

    pub fn hidden(&self) -> LentLifetimes {
        if self.lifetimes.include(self.elided) {
            LentLifetimes::Every
        } else {
            LentLifetimes::None
        }
    }

    pub fn generic(&self, generic: GenericId) -> LoanShape {
        self.generics
            .get(&generic)
            .cloned()
            .unwrap_or(LoanShape::Free)
    }
}
