use rustc_hash::FxHashSet;

use super::parameter_place::ParameterPlace;
use crate::core::BindingId;

pub struct Lender {
    parameter: BindingId,
    takers: FxHashSet<ParameterPlace>,
}

impl Lender {
    pub fn new(parameter: BindingId, takers: impl IntoIterator<Item = ParameterPlace>) -> Self {
        Self {
            parameter,
            takers: takers.into_iter().collect(),
        }
    }

    pub fn parameter(&self) -> BindingId {
        self.parameter
    }

    pub fn lends_to(&self, function: BindingId) -> bool {
        self.takers.iter().any(|taker| taker.function == function)
    }

    pub fn lends_to_place(&self, place: ParameterPlace) -> bool {
        self.takers.contains(&place)
    }
}
