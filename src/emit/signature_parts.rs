use super::helper_generics::HelperGenerics;
use crate::core::ClosureKind;

pub(super) struct SignatureParts {
    pub kind: ClosureKind,
    pub lifetimes: Vec<String>,
    pub generics: HelperGenerics,
    pub parameters: Vec<String>,
    pub result: String,
    pub precise_capture: String,
}
