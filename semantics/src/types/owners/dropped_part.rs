use crate::types::Type;

pub struct DroppedPart {
    pub ty: Type,
    declared: Option<Type>,
}

impl DroppedPart {
    pub fn declared_as(declared: &Type, ty: Type) -> Self {
        Self {
            ty,
            declared: Some(declared.clone()),
        }
    }

    pub fn argument(ty: &Type) -> Self {
        Self {
            ty: ty.clone(),
            declared: None,
        }
    }

    pub fn declared(&self) -> Option<&Type> {
        self.declared.as_ref()
    }
}
