use rustc_hash::{FxHashMap, FxHashSet};

use super::literal_hold::LiteralHold;
use super::literal_place::LiteralPlace;
use super::literal_uses::LiteralUses;
use super::pasted_literals::PastedLiterals;
use super::shown_program::ShownProgram;
use crate::source::Span;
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

    pub(in crate::types) fn one_types(
        &self,
        takes_one_type: impl Fn(GenericId) -> bool,
    ) -> FxHashMap<GenericId, Type> {
        (self.types_in_order())
            .filter(|(_, generic, _)| takes_one_type(*generic))
            .map(|(place, generic, types)| (generic, self.first_not_refused(place, types)))
            .collect()
    }

    pub(in crate::types) fn types_in_order(
        &self,
    ) -> impl Iterator<Item = (LiteralPlace, GenericId, Vec<Type>)> {
        (self.definition.scheme.params.iter().enumerate()).filter_map(|(type_parameter, param)| {
            let place = LiteralPlace {
                function: self.definition.binding,
                type_parameter,
            };
            Some((place, param.id, self.types_for(param.id)?))
        })
    }

    pub(in crate::types) fn floats_unfit_for(&self, generic: GenericId, ty: &Type) -> Vec<Span> {
        match self.unpinned_literal(generic) {
            Some(literal) if !Self::is_float(ty) => {
                PastedLiterals::of(self.definition.binding, self.program)
                    .floats_met_by_uses_of(literal)
            }
            _ => Vec::new(),
        }
    }

    fn is_float(ty: &Type) -> bool {
        matches!(ty, Type::Primitive(primitive) if primitive.is_float())
    }

    fn first_not_refused(&self, place: LiteralPlace, mut types: Vec<Type>) -> Type {
        let refused = self.program.refusals.types.count_at(place);
        let first = if refused < types.len() { refused } else { 0 };
        types.swap_remove(first)
    }

    fn types_for(&self, generic: GenericId) -> Option<Vec<Type>> {
        let literal = self.program.latest.literal_kind(generic)?;
        let default = Type::Primitive(literal.default_type());
        let mut types = self.fitting_uses(generic, &default);
        if self.a_use_passes(generic, &default) {
            types.insert(0, default);
        } else {
            types.push(default);
        }
        Some(types)
    }

    fn a_use_passes(&self, generic: GenericId, default: &Type) -> bool {
        (self.unpinned_literal(generic)).is_none_or(|literal| {
            PastedLiterals::of(self.definition.binding, self.program).a_use_passes(literal, default)
        })
    }

    fn fitting_uses(&self, generic: GenericId, default: &Type) -> Vec<Type> {
        let Some(literal) = self.unpinned_literal(generic) else {
            return Vec::new();
        };
        let flow = self.program.unpinned_flow.get();
        let hold = LiteralHold::of(literal, self.unpinned_literals(), flow);
        let mut fitting: Vec<Type> = Vec::new();
        for used in
            (self.uses.concrete(generic).cloned()).chain(self.float_added_by_a_caller(generic))
        {
            if used != *default && !fitting.contains(&used) && hold.fits(&used) {
                fitting.push(used);
            }
        }
        fitting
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

    fn unpinned_literals(&self) -> FxHashSet<GenericId> {
        (self.definition.scheme.params.iter())
            .filter_map(|param| self.unpinned_literal(param.id))
            .collect()
    }

    fn unpinned_literal(&self, generic: GenericId) -> Option<GenericId> {
        (self.program.unpinned).literal_for(generic, self.definition)
    }
}
