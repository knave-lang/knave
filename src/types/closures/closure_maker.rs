use crate::types::Type;

pub struct ClosureMaker;

impl ClosureMaker {
    pub fn has_type(ty: &Type) -> bool {
        matches!(ty, Type::Function(_, _, result) if matches!(**result, Type::Function(..)))
    }
}
