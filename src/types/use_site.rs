use super::ty::Type;
use super::use_kind::UseKind;
use crate::core::BindingId;

pub(super) struct UseSite {
    pub(super) enclosing: BindingId,
    pub(super) actual: Type,
    pub(super) kind: UseKind,
}
