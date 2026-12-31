use crate::core::ReferenceKind;
use crate::types::ty::PastedType;

pub(in crate::types) struct BorrowedStruct {
    pub(in crate::types) name: String,
    pub(in crate::types) written: PastedType,
    pub(in crate::types) shown: String,
    pub(in crate::types) access: ReferenceKind,
}
