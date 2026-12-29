use std::rc::Rc;

use crate::core::BindingId;
use crate::types::inferred_at::InferredAt;
use crate::types::ty::{GenericId, Type};

#[derive(Clone)]
pub(in crate::types) struct FieldReader {
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) owner: GenericId,
    pub(in crate::types) read: Type,
    pub(in crate::types) field: Rc<str>,
    pub(in crate::types) trait_binding: BindingId,
    pub(in crate::types) inferred_at: InferredAt,
}
