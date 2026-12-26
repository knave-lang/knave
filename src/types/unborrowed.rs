use super::ty::Type;

pub struct Unborrowed;

impl Unborrowed {
    pub fn of(value: &Type) -> &Type {
        match value {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::of(inner),
            _ => value,
        }
    }

    pub fn references_around(value: &Type) -> usize {
        match value {
            Type::Ref(_, inner) | Type::Mut(_, inner) => 1 + Self::references_around(inner),
            _ => 0,
        }
    }
}
