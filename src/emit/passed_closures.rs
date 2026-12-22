use super::closure_hold::ClosureHold;
use super::held_closures::HeldClosures;
use super::type_parts::TypeParts;
use crate::types::{GenericBinding, Type};

pub(super) struct PassedClosures<'t> {
    parameter: &'t Type,
    held: HeldClosures,
}

impl<'t> PassedClosures<'t> {
    pub(super) fn new(parameter: &'t Type, held: HeldClosures) -> Self {
        Self { parameter, held }
    }

    pub(super) fn reaching(&self, result: &HeldClosures) -> Type {
        GenericBinding::of(self.parameter, self.held.marked())
            .substitute(std::slice::from_ref(result.marked()))
            .remove(0)
    }

    pub(super) fn wherever_named_in(&self, result: &Type) -> Type {
        if result == self.parameter {
            return self.held.marked().clone();
        }
        match result {
            Type::Function(..) => ClosureHold::Unknown.marker(),
            _ => TypeParts::changed(result, |part| self.wherever_named_in(part)),
        }
    }
}
