use crate::core::Expr;
use crate::types::collections::Collection;
use crate::types::ty::Type;

pub(in crate::types) struct WalkedKey<'e> {
    pub(in crate::types) written: &'e Expr,
    pub(in crate::types) map: Option<Collection>,
}

impl WalkedKey<'_> {
    pub(in crate::types::forms) fn expected(&self) -> &Type {
        self.map
            .as_ref()
            .map_or(&Collection::INDEX, Collection::key)
    }
}
