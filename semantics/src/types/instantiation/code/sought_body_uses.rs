use std::rc::Rc;

use super::CompiledCode;
use crate::types::typed::TypedExpr;

pub(in crate::types::instantiation) enum SoughtBodyUses {
    Compiled(Rc<CompiledCode>),
    Every,
}

impl SoughtBodyUses {
    pub(in crate::types::instantiation) fn include(&self, used: &TypedExpr) -> bool {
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
