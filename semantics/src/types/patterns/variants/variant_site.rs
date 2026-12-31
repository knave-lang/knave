use crate::core::VariantInfo;
use crate::types::signatures::WrittenParts;
use crate::types::ty::Type;

pub(in crate::types) struct VariantSite {
    pub(in crate::types) info: VariantInfo,
    pub(in crate::types) type_arguments: Vec<Type>,
    pub(in crate::types) payload: Vec<Type>,
    pub(in crate::types) written: WrittenParts,
}
