use rustc_hash::FxHashSet;

use super::literal_flow::LiteralFlow;
use crate::types::open_literals::OpenProgram;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct LiteralHold<'a> {
    program: OpenProgram<'a>,
    flow: &'a LiteralFlow<'a>,
    joined: FxHashSet<GenericId>,
    callers: FxHashSet<GenericId>,
    siblings: FxHashSet<GenericId>,
}

impl<'a> LiteralHold<'a> {
    pub(in crate::types) fn of(
        literal: GenericId,
        siblings: FxHashSet<GenericId>,
        flow: &'a LiteralFlow<'a>,
    ) -> Self {
        Self {
            program: flow.program(),
            joined: flow.joined_with(literal),
            callers: flow.callers_of(literal),
            siblings,
            flow,
        }
    }

    pub(in crate::types) fn fits(&self, ty: &Type) -> bool {
        self.fits_every_number(ty) && self.meets_every_bound(ty) && self.every_callee_takes(ty)
    }

    fn fits_every_number(&self, ty: &Type) -> bool {
        (self.flow.numbers().iter())
            .filter(|number| self.joined.contains(&number.generic()))
            .all(|number| number.fits(ty))
    }

    fn meets_every_bound(&self, ty: &Type) -> bool {
        (self.joined.iter()).all(|generic| self.program.meets_bounds_of(*generic, ty))
    }

    fn every_callee_takes(&self, ty: &Type) -> bool {
        (self.flow.passes().iter())
            .filter(|pass| self.is_callee(pass.receiver()))
            .all(|pass| pass.passes(ty) || pass.passes_one_of(&self.joined))
    }

    fn is_callee(&self, generic: GenericId) -> bool {
        self.joined.contains(&generic)
            && !self.callers.contains(&generic)
            && !self.siblings.contains(&generic)
    }
}
