use crate::core::BindingId;
use crate::types::selfless_method::SelflessMethod;
use crate::types::{RustTrait, TypedTrait};

pub(in crate::types) struct CollectedTrait {
    pub(in crate::types) rust_trait: RustTrait,
    pub(in crate::types) definition: TypedTrait,
    pub(in crate::types) selfless: Vec<(BindingId, SelflessMethod)>,
}

impl CollectedTrait {
    pub(in crate::types) fn new(
        rust_trait: RustTrait,
        definition: TypedTrait,
        selfless: Vec<(BindingId, SelflessMethod)>,
    ) -> Self {
        Self {
            rust_trait,
            definition,
            selfless,
        }
    }
}
