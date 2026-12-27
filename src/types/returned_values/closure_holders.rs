use crate::types::{OpaqueTypes, Pipelines, RustTypeTable, Type};

#[derive(Clone, Copy)]
pub enum ClosureHolders {
    KnownToHold,
    AnyOpaque,
}

impl ClosureHolders {
    pub fn include(self, ty: &Type, rust_types: &RustTypeTable) -> bool {
        let known = Pipelines::new(rust_types).may_hold_a_closure(ty);
        match self {
            Self::KnownToHold => known,
            Self::AnyOpaque => known || OpaqueTypes::new(rust_types).occur_in(ty),
        }
    }
}
