use crate::types::ty::Type;

pub(in crate::types) struct WrittenArgument {
    pub(in crate::types) position: usize,
    pub(in crate::types) resolved: Type,
    pub(in crate::types) depth: usize,
}
