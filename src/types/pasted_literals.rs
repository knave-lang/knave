use rustc_hash::FxHashSet;

use super::literal_flow::LiteralFlow;
use super::open_program::OpenProgram;
use super::open_use::OpenUse;
use super::ty::{GenericId, Type};
use crate::core::BindingId;

pub(super) struct PastedLiterals<'a> {
    program: OpenProgram<'a>,
    flow: &'a LiteralFlow<'a>,
    still_literal: FxHashSet<GenericId>,
}

impl<'a> PastedLiterals<'a> {
    pub(super) fn of(
        pasted: BindingId,
        program: OpenProgram<'a>,
        flow: &'a LiteralFlow<'a>,
    ) -> Self {
        let written: FxHashSet<GenericId> = (program.uses_of(pasted).into_iter())
            .flat_map(|entry| entry.target().literals().iter())
            .collect();
        let with_a_number = (flow.numbers().iter())
            .map(|number| number.generic)
            .filter(|generic| !written.contains(generic))
            .collect();
        let still_literal = flow.grown_from(with_a_number, |caller, receiver, literals| {
            (literals.contains(&receiver) && !written.contains(&caller)).then_some(caller)
        });
        Self {
            program,
            flow,
            still_literal,
        }
    }

    pub(super) fn every_use_decides(&self, literal: GenericId) -> bool {
        self.open_uses_of(&self.receivers_of(literal))
            .next()
            .is_none()
    }

    pub(super) fn a_use_passes(&self, literal: GenericId, default: &Type) -> bool {
        let receivers = self.receivers_of(literal);
        let taking_the_default = (self.flow.passes().iter())
            .filter(|pass| receivers.contains(&pass.receiver))
            .filter(|pass| pass.passed.as_ref() == Some(default))
            .count();
        let left_open: usize = (self.open_uses_of(&receivers))
            .map(|open| open.count_of(&receivers))
            .sum();
        taking_the_default > left_open
    }

    fn receivers_of(&self, literal: GenericId) -> FxHashSet<GenericId> {
        let start = FxHashSet::from_iter([literal]);
        (self.flow).grown_from(start, |caller, receiver, receivers| {
            (receivers.contains(&receiver) && !self.still_literal.contains(&caller))
                .then_some(caller)
        })
    }

    fn open_uses_of(&self, receivers: &FxHashSet<GenericId>) -> impl Iterator<Item = &OpenUse> {
        (self.program.typed().literal_generics.open_uses().iter())
            .filter(|open| open.meets_any(receivers) && !open.meets_any(&self.still_literal))
    }
}
