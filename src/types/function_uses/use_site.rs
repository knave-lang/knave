use super::use_kind::UseKind;
use crate::core::BindingId;
use crate::types::ty::Type;

pub(in crate::types) struct UseSite {
    pub(in crate::types) enclosing: BindingId,
    pub(in crate::types) actual: Type,
    pub(in crate::types) kind: UseKind,
}
