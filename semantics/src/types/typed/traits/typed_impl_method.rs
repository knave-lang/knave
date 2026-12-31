use crate::core::BindingId;
use crate::types::signatures::ReceiverKind;

#[derive(Clone, Copy)]
pub struct TypedImplMethod {
    pub binding: BindingId,
    pub receiver: Option<ReceiverKind>,
}
