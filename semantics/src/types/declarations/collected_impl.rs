use crate::types::{Implementor, TypedTraitImpl};

pub(in crate::types) struct CollectedImpl {
    pub(in crate::types) implementor: Implementor,
    pub(in crate::types) definition: TypedTraitImpl,
}

impl CollectedImpl {
    pub(in crate::types) fn new(implementor: Implementor, definition: TypedTraitImpl) -> Self {
        Self {
            implementor,
            definition,
        }
    }
}
