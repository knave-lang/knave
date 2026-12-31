use crate::core::VariantInfo;
use crate::types::ty::Type;
use crate::types::written_parameters::WrittenParts;

pub(in crate::types) struct VariantSite {
    pub(in crate::types) info: VariantInfo,
    pub(in crate::types) type_arguments: Vec<Type>,
    pub(in crate::types) payload: Vec<Type>,
    pub(in crate::types) written: WrittenParts,
}
