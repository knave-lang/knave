use crate::types::pasted_type::PastedType;
use crate::types::ty::Type;

pub(in crate::types) trait PastedTypes {
    fn pasted_in_signature(&self, ty: &Type) -> PastedType;
}
