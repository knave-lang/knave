use super::types::RustTypes;
use crate::types::GenericParam;

#[derive(Clone, Copy, Default)]
pub(super) struct TypeParameters<'a> {
    declared: &'a [GenericParam],
}

impl<'a> TypeParameters<'a> {
    pub(super) fn new(declared: &'a [GenericParam]) -> Self {
        Self { declared }
    }

    pub(super) fn hide(self, rust_name: &str) -> bool {
        (self.declared.iter()).any(|parameter| RustTypes::generic_name(parameter) == rust_name)
    }
}
