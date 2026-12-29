use crate::types::Borrow;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LentExtent {
    Place,
    Referent,
}

impl From<Borrow> for LentExtent {
    fn from(borrow: Borrow) -> Self {
        match borrow {
            Borrow::Passthrough | Borrow::Reborrow => Self::Referent,
            _ => Self::Place,
        }
    }
}
