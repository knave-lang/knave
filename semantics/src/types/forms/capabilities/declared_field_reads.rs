use crate::core::BindingId;
use crate::types::fields::FieldRead;
use crate::types::ty::Type;

pub(in crate::types) trait DeclaredFieldReads {
    fn declared_read(&self, owner: BindingId, field: &str, arguments: &[Type])
    -> Option<FieldRead>;
}
