use crate::core::BindingId;
use crate::types::ty::Type;

pub(in crate::types) type ReachedStruct = (BindingId, Vec<Type>);
