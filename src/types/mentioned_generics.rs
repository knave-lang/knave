use super::ty::{GenericId, Type};

pub struct MentionedGenerics;

impl MentionedGenerics {
    pub fn of(ty: &Type) -> Vec<GenericId> {
        let mut generics = Vec::new();
        Self::collect(ty, &mut generics);
        generics
    }

    fn collect(ty: &Type, generics: &mut Vec<GenericId>) {
        match ty {
            Type::Generic(generic) if generics.contains(generic) => {}
            Type::Generic(generic) => generics.push(*generic),
            _ => {
                for part in ty.parts() {
                    Self::collect(part, generics);
                }
            }
        }
    }
}
