use super::slot::Slot;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotOrigin<'t> {
    Lifetime(Lifetime),
    Generic(GenericId),
    Function(&'t Type),
    Captures,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeSlot<'t> {
    pub slot: Slot,
    pub origin: SlotOrigin<'t>,
}
