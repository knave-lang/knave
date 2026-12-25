use super::helper_generics::HelperGenerics;
use crate::core::ClosureKind;

pub(super) struct SignatureParts {
    pub kind: ClosureKind,
    pub lifetimes: Vec<String>,
    pub generics: HelperGenerics,
    pub parameters: Vec<String>,
    pub result: String,
    pub has_opaque_result: bool,
    pub precise_capture: String,
}
