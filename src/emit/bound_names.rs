use crate::types::{TypedBinder, TypedPattern};

#[derive(Clone, Copy)]
pub enum BoundNames<'b> {
    Unbound,
    AlwaysUsed,
    Local(&'b TypedBinder),
    Parameter(&'b TypedBinder),
    Pattern(&'b TypedPattern),
}

impl BoundNames<'_> {
    pub fn leave_lasting_values_in_place(self) -> bool {
        matches!(self, Self::Parameter(_) | Self::Pattern(_))
    }
}
