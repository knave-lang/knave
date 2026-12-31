use crate::core::BindingId;
use crate::types::fields::FieldRead;
use crate::types::ty::Type;

pub(in crate::types) struct ReachingRead {
    pub(in crate::types) owner: BindingId,
    pub(in crate::types) arguments: Vec<Type>,
    pub(in crate::types) read: FieldRead,
}
