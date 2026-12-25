use super::owner_rules::OwnerRules;
use crate::core::BindingId;
use crate::types::{Type, TypedExpr};

#[derive(Clone, Copy)]
pub enum StoreTarget<'e> {
    Local(BindingId, &'e Type),
    Through(BindingId),
    Elsewhere,
}

impl StoreTarget<'_> {
    pub fn is_kept_after(self, rules: &OwnerRules<'_>, code: &TypedExpr) -> bool {
        match self {
            Self::Local(local, ty) => {
                rules.locals().is_used_after(local, code) || rules.held_borrows().drop_may_read(ty)
            }
            Self::Through(_) | Self::Elsewhere => true,
        }
    }
}
