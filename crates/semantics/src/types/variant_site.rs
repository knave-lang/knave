use super::ty::Type;
use super::written_parameters::WrittenParts;
use crate::core::VariantInfo;

pub(super) struct VariantSite {
    pub(super) info: VariantInfo,
    pub(super) type_arguments: Vec<Type>,
    pub(super) payload: Vec<Type>,
    pub(super) written: WrittenParts,
}
