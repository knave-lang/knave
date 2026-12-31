use crate::core::BindingId;
use crate::types::receiver_kind::ReceiverKind;

#[derive(Clone, Copy)]
pub struct TypedImplMethod {
    pub binding: BindingId,
    pub receiver: Option<ReceiverKind>,
}
