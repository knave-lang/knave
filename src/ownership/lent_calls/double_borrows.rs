use crate::types::Type;

pub struct DoubleBorrows;

impl DoubleBorrows {
    pub fn are_in(ty: &Type) -> bool {
        matches!(ty, Type::Ref(_, inner) if inner.is_reference())
            || ty.parts().into_iter().any(Self::are_in)
    }
}
