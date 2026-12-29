use super::derive_source::DeriveSource;
use crate::core::BindingId;
use crate::types::definition_kind::DefinitionKind;

#[derive(Clone, Copy)]
pub(in crate::types) struct DeriveCandidate {
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) kind: DefinitionKind,
    pub(in crate::types) trait_binding: BindingId,
    pub(in crate::types) source: DeriveSource,
}
