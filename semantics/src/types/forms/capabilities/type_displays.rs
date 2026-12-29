use crate::types::ty::Type;

pub(in crate::types) trait TypeDisplays {
    fn describe(&mut self, ty: &Type) -> String;
}
