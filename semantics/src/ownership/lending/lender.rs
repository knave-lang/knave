use rustc_hash::FxHashSet;

use super::parameter_place::ParameterPlace;
use crate::core::BindingId;

pub struct Lender {
    pub parameter: BindingId,
    pub takers: FxHashSet<ParameterPlace>,
}

impl Lender {
    pub fn lends_to(&self, function: BindingId) -> bool {
        self.takers.iter().any(|taker| taker.function == function)
    }
}
