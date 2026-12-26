use crate::core::BindingId;
use crate::types::ty::Type;

pub(in crate::types) struct EnteredField {
    pub(in crate::types) owner: BindingId,
    pub(in crate::types) ty: Type,
}
