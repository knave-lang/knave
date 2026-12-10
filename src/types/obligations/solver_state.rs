use crate::types::bounds::ImpliedBounds;
use crate::types::unifier::Unifier;

pub(in crate::types) struct SolverState<'a> {
    pub(in crate::types) unifier: &'a mut Unifier,
    pub(in crate::types) implied_bounds: &'a mut ImpliedBounds,
}
