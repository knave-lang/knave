use crate::types::ty::Type;

pub(in crate::types) trait PlainTypeDisplays {
    fn show(&self, ty: &Type) -> String;
}
