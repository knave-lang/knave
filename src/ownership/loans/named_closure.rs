use super::holdings::Holdings;
use crate::core::BindingId;
use crate::types::TypedLambda;

pub struct NamedClosure<'w> {
    pub binding: BindingId,
    pub lambda: &'w TypedLambda,
    pub held: Holdings,
}
