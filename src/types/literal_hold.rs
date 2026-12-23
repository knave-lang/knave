use rustc_hash::FxHashSet;

use super::literal_fit::LiteralFit;
use super::literal_flow::LiteralFlow;
use super::open_program::OpenProgram;
use super::ty::{GenericId, Type};

pub(super) struct LiteralHold<'a> {
    program: OpenProgram<'a>,
    flow: &'a LiteralFlow<'a>,
    joined: FxHashSet<GenericId>,
    callers: FxHashSet<GenericId>,
}

impl<'a> LiteralHold<'a> {
    pub(super) fn of(
        literal: GenericId,
        program: OpenProgram<'a>,
        flow: &'a LiteralFlow<'a>,
    ) -> Self {
        Self {
            program,
            joined: flow.joined_with(literal),
            callers: flow.callers_of(literal),
            flow,
        }
    }

    pub(super) fn fits(&self, ty: &Type) -> bool {
        self.fits_every_number(ty) && self.meets_every_bound(ty) && self.every_callee_takes(ty)
    }

    pub(super) fn every_use_decides(&self) -> bool {
        let literals = &self.program.typed().literal_generics;
        !(self.callers.iter()).any(|caller| literals.is_left_open(*caller))
    }

    fn fits_every_number(&self, ty: &Type) -> bool {
        (self.flow.numbers().iter())
            .filter(|number| self.joined.contains(&number.generic))
            .all(|number| LiteralFit::fits(number.value, ty))
    }

    fn meets_every_bound(&self, ty: &Type) -> bool {
        (self.joined.iter()).all(|generic| self.program.meets_bounds_of(*generic, ty))
    }

    fn every_callee_takes(&self, ty: &Type) -> bool {
        (self.flow.passes().iter())
            .filter(|pass| self.is_callee(pass.receiver))
            .all(|pass| pass.passed.as_ref() == Some(ty) || pass.passes_one_of(&self.joined))
    }

    fn is_callee(&self, generic: GenericId) -> bool {
        self.joined.contains(&generic) && !self.callers.contains(&generic)
    }
}
