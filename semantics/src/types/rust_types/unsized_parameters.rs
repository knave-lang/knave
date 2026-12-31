use rustc_hash::FxHashSet;

use super::RustTypeTable;
use crate::core::BindingId;

pub struct UnsizedParameters(FxHashSet<(BindingId, usize)>);

impl UnsizedParameters {
    pub fn of(table: &RustTypeTable) -> Self {
        let parameters = (table.types.iter()).flat_map(|(binding, rust_type)| {
            (0..rust_type.params.len()).map(|position| (*binding, position))
        });
        Self(
            parameters
                .filter(|(binding, position)| table.parameter_may_be_unsized(*binding, *position))
                .collect(),
        )
    }

    pub fn include(&self, parameter: (BindingId, usize)) -> bool {
        self.0.contains(&parameter)
    }
}
