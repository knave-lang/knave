use crate::types::Type;

pub struct NativeSignature {
    pub parameters: Vec<Type>,
    pub result: Type,
}
