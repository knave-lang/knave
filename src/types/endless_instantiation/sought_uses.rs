use super::{CompiledBodies, SoughtBodyUses};
use crate::types::typed::TypedDefinition;

pub(super) enum SoughtUses<'p> {
    Compiled(CompiledBodies<'p>),
    Every,
}

impl<'p> SoughtUses<'p> {
    pub(super) fn within(&mut self, definition: &'p TypedDefinition) -> SoughtBodyUses {
        match self {
            Self::Compiled(bodies) => SoughtBodyUses::Compiled(bodies.of(definition)),
            Self::Every => SoughtBodyUses::Every,
        }
    }
}
