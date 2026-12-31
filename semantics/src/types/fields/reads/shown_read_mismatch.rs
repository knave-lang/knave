use crate::types::ty::PastedType;

pub(in crate::types) struct ShownReadMismatch {
    pub(in crate::types) owner: String,
    pub(in crate::types) field: String,
    pub(in crate::types) read: PastedType,
    pub(in crate::types) bound: PastedType,
}
