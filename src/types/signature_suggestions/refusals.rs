use super::refused_signatures::RefusedSignatures;
use super::refused_types::RefusedTypes;

#[derive(Default)]
pub struct Refusals {
    pub types: RefusedTypes,
    pub signatures: RefusedSignatures,
}
