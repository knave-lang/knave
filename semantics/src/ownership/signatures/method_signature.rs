use crate::types::{ReceiverKind, Type, TypedDefinition};

pub struct MethodSignature<'m> {
    pub definition: &'m TypedDefinition,
    pub ty: &'m Type,
    pub receiver: Option<ReceiverKind>,
}
