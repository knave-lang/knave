use super::held_functions::HeldFunctions;
use crate::types::{AccessPath, AccessStep};

pub(super) struct TypePlaces;

impl TypePlaces {
    pub(super) fn at_path<K>(path: &AccessPath<K>, held: HeldFunctions) -> Option<HeldFunctions> {
        (path.steps().iter().rev()).try_fold(held, |held, step| Self::at_step(step, held))
    }

    pub(super) fn in_element(held: HeldFunctions) -> Option<HeldFunctions> {
        Self::at_step(&AccessStep::Index(()), held)
    }

    fn at_step<K>(step: &AccessStep<K>, held: HeldFunctions) -> Option<HeldFunctions> {
        step.type_part().map(|part| held.within(part))
    }
}
