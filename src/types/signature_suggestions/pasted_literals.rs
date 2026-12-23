use rustc_hash::FxHashSet;

use super::literal_flow::LiteralFlow;
use super::shown_program::ShownProgram;
use crate::core::{BindingId, PrimitiveType};
use crate::source::Span;
use crate::types::open_literals::LiteralKind;
use crate::types::open_literals::OpenProgram;
use crate::types::open_literals::OpenUse;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct PastedLiterals<'a> {
    program: OpenProgram<'a>,
    flow: &'a LiteralFlow<'a>,
    still_literal: FxHashSet<GenericId>,
    still_float: FxHashSet<GenericId>,
}

impl<'a> PastedLiterals<'a> {
    pub(in crate::types) fn of(pasted: BindingId, shown: ShownProgram<'a>) -> Self {
        let program = shown.unpinned;
        let flow = shown.unpinned_flow.get();
        let written: FxHashSet<GenericId> = (program.uses_of(pasted).into_iter())
            .flat_map(|entry| entry.target().literals().iter())
            .collect();
        let holding = |holds: fn(LiteralKind) -> bool| {
            let numbers = (flow.numbers().iter())
                .filter(|number| holds(number.kind()))
                .map(|number| number.generic())
                .filter(|generic| !written.contains(generic))
                .collect();
            flow.grown_from(numbers, |caller, receiver, literals| {
                (literals.contains(&receiver) && !written.contains(&caller)).then_some(caller)
            })
        };
        Self {
            program,
            flow,
            still_literal: holding(|_| true),
            still_float: holding(|kind| kind == LiteralKind::Float),
        }
    }

    pub(in crate::types) fn every_open_use_takes(
        &self,
        literal: GenericId,
        given_one_type: &FxHashSet<GenericId>,
        accepts: impl Fn(PrimitiveType) -> bool,
    ) -> bool {
        self.open_uses_of(&self.flow.callers_of(literal))
            .filter(|open| !open.meets_any(given_one_type))
            .all(|open| (self.kind_at(open)).is_some_and(|kind| accepts(kind.default_type())))
    }

    pub(in crate::types) fn a_use_passes(&self, literal: GenericId, default: &Type) -> bool {
        let receivers = self.flow.callers_of(literal);
        let taking_the_default = (self.flow.passes().iter())
            .filter(|pass| receivers.contains(&pass.receiver()))
            .filter(|pass| pass.passes(default))
            .count();
        let left_open: usize = (self.open_uses_of(&receivers))
            .filter(|open| self.kind_at(open).is_none())
            .map(|open| open.count_of(&receivers))
            .sum();
        taking_the_default > left_open
    }

    pub(in crate::types) fn a_caller_adds_a_float(&self, literal: GenericId) -> bool {
        !(self.still_float).is_disjoint(&self.flow.callers_of(literal))
    }

    pub(in crate::types) fn floats_met_by_uses_of(&self, literal: GenericId) -> Vec<Span> {
        let receivers = self.flow.callers_of(literal);
        let passed_on = (self.flow.numbers().iter())
            .filter(|number| receivers.contains(&number.generic()))
            .filter(|number| number.kind() == LiteralKind::Float)
            .map(|number| number.span());
        (self.open_uses_of(&receivers))
            .flat_map(|open| open.floats().iter().copied())
            .chain(passed_on)
            .collect()
    }

    fn open_uses_of(&self, receivers: &FxHashSet<GenericId>) -> impl Iterator<Item = &OpenUse> {
        (self.program.typed().literal_generics.open_uses().iter())
            .filter(|open| open.meets_any(receivers))
    }

    fn kind_at(&self, open: &OpenUse) -> Option<LiteralKind> {
        let received = if open.meets_any(&self.still_float) {
            Some(LiteralKind::Float)
        } else {
            (open.meets_any(&self.still_literal)).then_some(LiteralKind::Integer)
        };
        LiteralKind::merge(open.number(), received)
    }
}
