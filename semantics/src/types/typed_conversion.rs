use super::texts::HeldText;
use super::ty::Type;
use crate::core::BindingId;

#[derive(Clone)]
pub struct TypedConversion {
    pub enum_binding: BindingId,
    pub variant: usize,
    pub error: Type,
}

impl TypedConversion {
    pub fn converts(&self, error: &Type) -> bool {
        self.error == *error
    }

    pub fn converts_the_text_of(&self, error: &Type) -> bool {
        HeldText::new(&self.error).alike() == HeldText::new(error).alike()
    }
}
