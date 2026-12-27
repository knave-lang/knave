use std::rc::Rc;

use super::{CompiledBodies, CompiledCode};
use crate::types::typed::{TypedDefinition, TypedExpr};

pub(super) enum SoughtUses<'p> {
    Compiled(CompiledBodies<'p>),
    Every,
}

pub(super) enum SoughtBodyUses {
    Compiled(Rc<CompiledCode>),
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

impl SoughtBodyUses {
    pub(super) fn include(&self, used: &TypedExpr) -> bool {
        match self {
            Self::Compiled(code) => code.surely_uses(used),
            Self::Every => true,
        }
    }
}

impl Default for SoughtBodyUses {
    fn default() -> Self {
        Self::Compiled(Rc::default())
    }
}
