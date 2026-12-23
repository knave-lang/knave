use rustc_hash::FxHashMap;

use super::literal_hold::LiteralHold;
use super::literal_uses::LiteralUses;
use super::pasted_literals::PastedLiterals;
use super::shown_program::ShownProgram;
use crate::types::open_literals::LiteralKind;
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

    pub(in crate::types) fn preferred_types(
        &self,
        takes_one_type: impl Fn(GenericId) -> bool,
    ) -> FxHashMap<GenericId, Type> {
        (self.types_in_order(takes_one_type).into_iter())
            .map(|(generic, mut types)| (generic, types.swap_remove(0)))
            .collect()
    }

    pub(in crate::types) fn types_in_order(
        &self,
        takes_one_type: impl Fn(GenericId) -> bool,
    ) -> Vec<(GenericId, Vec<Type>)> {
        (self.definition.scheme.params.iter())
            .filter(|param| takes_one_type(param.id))
            .filter_map(|param| Some((param.id, self.types_for(param.id)?)))
            .collect()
    }

    fn types_for(&self, generic: GenericId) -> Option<Vec<Type>> {
        let literal = self.program.latest.literal_kind(generic)?;
        let default = Type::Primitive(literal.default_type());
        let Some(hold) = self.hold(generic) else {
            return Some(vec![default]);
        };
        let (fitting, unfit): (Vec<Type>, Vec<Type>) = (self.other_uses(generic, &default))
            .into_iter()
            .partition(|used| hold.fits(used));
        let mut types = fitting;
        let position = if self.a_use_passes(generic, &default) {
            0
        } else {
            types.len()
        };
        types.insert(position, default);
        types.extend(
            unfit
                .into_iter()
                .filter(|used| hold.fits_every_pattern(used)),
        );
        Some(types)
    }

    fn hold(&self, generic: GenericId) -> Option<LiteralHold<'a>> {
        let literal = self.unpinned_literal(generic)?;
        Some(LiteralHold::of(literal, self.program.unpinned_flow.get()))
    }

    fn a_use_passes(&self, generic: GenericId, default: &Type) -> bool {
        (self.unpinned_literal(generic)).is_none_or(|literal| {
            PastedLiterals::of(self.definition.binding, self.program).a_use_passes(literal, default)
        })
    }

    fn other_uses(&self, generic: GenericId, default: &Type) -> Vec<Type> {
        let used =
            (self.uses.concrete(generic).cloned()).chain(self.float_added_by_a_caller(generic));
        let mut others = Vec::new();
        for ty in used {
            if ty != *default && !others.contains(&ty) {
                others.push(ty);
            }
        }
        others
    }

    fn float_added_by_a_caller(&self, generic: GenericId) -> Option<Type> {
        (self.a_caller_adds_a_float(generic))
            .then(|| Type::Primitive(LiteralKind::Float.default_type()))
    }

    fn a_caller_adds_a_float(&self, generic: GenericId) -> bool {
        (self.unpinned_literal(generic)).is_some_and(|literal| {
            PastedLiterals::of(self.definition.binding, self.program).a_caller_adds_a_float(literal)
        })
    }

    fn unpinned_literal(&self, generic: GenericId) -> Option<GenericId> {
        (self.program.unpinned).literal_for(generic, self.definition)
    }
}
