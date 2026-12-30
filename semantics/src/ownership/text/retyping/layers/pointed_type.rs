use crate::types::Type;

pub struct PointedType;

impl PointedType {
    pub fn behind(pointer: &Type) -> Option<Type> {
        match pointer {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Some((**inner).clone()),
            Type::Named(_, arguments) => arguments.first().cloned(),
            _ => None,
        }
    }

    pub fn around(outer: &Type, written: &Type, decided: &Type) -> Type {
        match outer {
            _ if written == decided => outer.clone(),
            _ if outer == written => decided.clone(),
            Type::Ref(lifetime, inner) => {
                Type::Ref(*lifetime, Box::new(Self::around(inner, written, decided)))
            }
            Type::Mut(lifetime, inner) => {
                Type::Mut(*lifetime, Box::new(Self::around(inner, written, decided)))
            }
            _ => decided.referent().clone(),
        }
    }
}
