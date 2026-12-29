use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub trait Parameterized {
    fn parameter_bindings(&self) -> impl Iterator<Item = BindingId> + Clone + '_;

    fn positions_of(&self, parameters: &FxHashSet<BindingId>) -> FxHashSet<usize> {
        self.parameter_bindings()
            .enumerate()
            .filter(|(_, binding)| parameters.contains(binding))
            .map(|(position, _)| position)
            .collect()
    }
}
