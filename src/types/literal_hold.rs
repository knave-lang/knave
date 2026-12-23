use rustc_hash::{FxHashMap, FxHashSet};

use super::literal_fit::LiteralFit;
use super::literal_flow::LiteralFlow;
use super::open_program::OpenProgram;
use super::ty::{GenericId, Type};
use crate::types::GenericAnswer;

pub(super) struct LiteralHold<'a> {
    program: OpenProgram<'a>,
    flow: LiteralFlow<'a>,
    joined: FxHashSet<GenericId>,
    callers: FxHashSet<GenericId>,
}

impl<'a> LiteralHold<'a> {
    pub(super) fn of(literal: GenericId, program: OpenProgram<'a>) -> Self {
        let flow = LiteralFlow::of(program);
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

    fn fits_every_number(&self, ty: &Type) -> bool {
        (self.flow.numbers().iter())
            .filter(|number| self.joined.contains(&number.generic))
            .all(|number| LiteralFit::fits(number.value, ty))
    }

    fn meets_every_bound(&self, ty: &Type) -> bool {
        (self.joined.iter()).all(|generic| self.meets_bounds_of(*generic, ty))
    }

    fn meets_bounds_of(&self, generic: GenericId, ty: &Type) -> bool {
        let typed = self.program.typed;
        let traits = typed.declarations.traits().table();
        let replacement = FxHashMap::from_iter([(generic, ty.clone())]);
        (typed.generics.get(&generic).into_iter())
            .flat_map(|param| &param.bounds)
            .all(|bound| {
                traits.satisfies(
                    &bound.substituted(&replacement),
                    ty,
                    &GenericAnswer::never(),
                )
            })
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
