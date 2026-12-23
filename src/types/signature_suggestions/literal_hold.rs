use rustc_hash::FxHashSet;

use super::literal_flow::LiteralFlow;
use super::open_number::OpenNumber;
use crate::types::open_literals::OpenProgram;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct LiteralHold<'a> {
    program: OpenProgram<'a>,
    flow: &'a LiteralFlow<'a>,
    joined: FxHashSet<GenericId>,
}

impl<'a> LiteralHold<'a> {
    pub(in crate::types) fn of(literal: GenericId, flow: &'a LiteralFlow<'a>) -> Self {
        Self {
            program: flow.program(),
            joined: flow.joined_with(literal),
            flow,
        }
    }

    pub(in crate::types) fn fits(&self, ty: &Type) -> bool {
        self.fits_every_number(ty) && self.meets_every_bound(ty)
    }

    pub(in crate::types) fn fits_every_pattern(&self, ty: &Type) -> bool {
        (self.numbers())
            .filter(|number| number.is_matched())
            .all(|number| number.fits(ty))
    }

    fn fits_every_number(&self, ty: &Type) -> bool {
        self.numbers().all(|number| number.fits(ty))
    }

    fn numbers(&self) -> impl Iterator<Item = &OpenNumber<'a>> {
        (self.flow.numbers().iter()).filter(|number| self.joined.contains(&number.generic()))
    }

    fn meets_every_bound(&self, ty: &Type) -> bool {
        (self.joined.iter()).all(|generic| self.program.meets_bounds_of(*generic, ty))
    }
}
