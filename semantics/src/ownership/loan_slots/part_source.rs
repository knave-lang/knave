use std::rc::Rc;

use super::part_moves::PartMoves;
use super::slot_links::SlotLinks;
use crate::core::{BindingId, FieldLabel};
use crate::types::Type;

pub enum TracedPart<'e> {
    Payload(BindingId, usize),
    Field(BindingId, usize),
    NamedField(BindingId, &'e str),
    FieldOf(&'e Type, &'e FieldLabel),
    BuiltAlong(SlotLinks),
}

pub trait PartSource {
    fn moves_of(&self, part: TracedPart<'_>) -> Rc<PartMoves>;
}
