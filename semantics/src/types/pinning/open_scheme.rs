use rustc_hash::FxHashMap;

use crate::types::literal_kind::LiteralKind;
use crate::types::ty::{GenericId, Scheme};

pub struct OpenScheme {
    scheme: Scheme,
    literals: FxHashMap<GenericId, LiteralKind>,
}

impl OpenScheme {
    pub(super) fn new(scheme: Scheme, literals: FxHashMap<GenericId, LiteralKind>) -> Self {
        Self { scheme, literals }
    }

    pub(in crate::types) fn scheme(&self) -> &Scheme {
        &self.scheme
    }

    pub(in crate::types) fn literal(&self, generic: GenericId) -> Option<LiteralKind> {
        self.literals.get(&generic).copied()
    }
}
