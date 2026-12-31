use rustc_hash::FxHashMap;

use super::owning_parameters::OwningParameters;
use crate::core::BindingId;
use crate::types::Type;

pub struct CalleeParameters<'a> {
    pub types: &'a FxHashMap<BindingId, Vec<Type>>,
    pub owners: &'a OwningParameters<'a>,
}

impl<'a> CalleeParameters<'a> {
    pub fn new(
        types: &'a FxHashMap<BindingId, Vec<Type>>,
        owners: &'a OwningParameters<'a>,
    ) -> Self {
        Self { types, owners }
    }
}
