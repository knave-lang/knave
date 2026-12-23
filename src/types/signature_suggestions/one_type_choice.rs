use rustc_hash::FxHashMap;

use super::literal_hold::LiteralHold;
use super::literal_uses::LiteralUses;
use super::pasted_literals::PastedLiterals;
use super::shown_program::ShownProgram;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct OneTypeChoice<'u, 'a> {
    definition: &'a TypedDefinition,
    uses: &'u LiteralUses<'a>,
    program: ShownProgram<'a>,
}

impl<'u, 'a> OneTypeChoice<'u, 'a> {
    pub(in crate::types) fn new(
        definition: &'a TypedDefinition,
        uses: &'u LiteralUses<'a>,
        program: ShownProgram<'a>,
    ) -> Self {
        Self {
            definition,
            uses,
            program,
        }
    }

    pub(in crate::types) fn one_types(
        &self,
        takes_one_type: impl Fn(GenericId) -> bool,
    ) -> FxHashMap<GenericId, Type> {
        (self.definition.scheme.params.iter())
            .filter(|param| takes_one_type(param.id))
            .filter_map(|param| Some((param.id, self.one_type(param.id)?)))
            .collect()
    }

    fn one_type(&self, generic: GenericId) -> Option<Type> {
        let literal = self.program.latest.literal_kind(generic)?;
        let default = Type::Primitive(literal.default_type());
        if self.a_use_passes(generic, &default) {
            return Some(default);
        }
        let fitting = self.fitting_use(generic, &default);
        Some(fitting.cloned().unwrap_or(default))
    }

    fn a_use_passes(&self, generic: GenericId, default: &Type) -> bool {
        self.uses.concrete(generic).any(|used| used == default)
            && (self.unpinned_literal(generic)).is_none_or(|literal| {
                PastedLiterals::of(self.definition.binding, self.program)
                    .a_use_passes(literal, default)
            })
    }

    fn fitting_use(&self, generic: GenericId, default: &Type) -> Option<&'a Type> {
        let literal = self.unpinned_literal(generic)?;
        let flow = self.program.unpinned_flow.get();
        let hold = LiteralHold::of(literal, self.program.unpinned, flow);
        (self.uses.concrete(generic)).find(|used| *used != default && hold.fits(used))
    }

    fn unpinned_literal(&self, generic: GenericId) -> Option<GenericId> {
        (self.program.unpinned).literal_for(generic, self.definition)
    }
}
