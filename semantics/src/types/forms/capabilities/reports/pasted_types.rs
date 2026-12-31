use crate::types::ty::{PastedType, Type};

pub(in crate::types) trait PastedTypes {
    fn pasted_as_code(&self, ty: &Type) -> PastedType;
}
