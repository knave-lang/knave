use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlaceUse {
    Read,
    Borrowed,
}

impl PlaceUse {
    pub fn within(outer_forms: &[&TypedExpr]) -> Self {
        (outer_forms.iter().rev())
            .find(|form| !Self::is_a_field(form))
            .map_or(Self::Read, |form| Self::of_a_part(form))
    }

    pub fn of_a_part(whole: &TypedExpr) -> Self {
        match &whole.kind {
            TypedExprKind::Borrow(..) => Self::Borrowed,
            _ => Self::Read,
        }
    }

    pub fn lends(self, place: &TypedExpr) -> bool {
        self == Self::Borrowed && Self::is_a_field(place)
    }

    pub fn is_a_field(form: &TypedExpr) -> bool {
        matches!(form.kind, TypedExprKind::Struct(TypedStructExpr::Field(..)))
    }
}
