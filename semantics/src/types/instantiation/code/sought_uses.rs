use super::{CompiledBodies, SoughtBodyUses};
use crate::types::typed::TypedDefinition;

pub(in crate::types::instantiation) enum SoughtUses<'p> {
    Compiled(CompiledBodies<'p>),
    Every,
}

impl<'p> SoughtUses<'p> {
    pub(in crate::types::instantiation) fn within(
        &mut self,
        definition: &'p TypedDefinition,
    ) -> SoughtBodyUses {
        match self {
            Self::Compiled(bodies) => SoughtBodyUses::Compiled(bodies.of(definition)),
            Self::Every => SoughtBodyUses::Every,
        }
    }
}
