use rustc_hash::FxHashMap;

use super::literal_uses::LiteralUses;
use super::one_type_choice::OneTypeChoice;
use super::shown_program::ShownProgram;
use super::suggested_scheme::SuggestedScheme;
use super::suggested_signature::SuggestedSignature;
use super::type_trials::TypeTrials;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct LiteralTrials<'u, 'a> {
    signature: SuggestedSignature<'u, 'a>,
    choice: OneTypeChoice<'u, 'a>,
}

impl<'u, 'a> LiteralTrials<'u, 'a> {
    pub(in crate::types) fn new(
        definition: &'a TypedDefinition,
        uses: &'u LiteralUses<'a>,
        program: ShownProgram<'a>,
    ) -> Self {
        Self {
            signature: SuggestedSignature::new(definition, uses, program),
            choice: OneTypeChoice::new(definition, uses, program),
        }
    }

    pub(in crate::types) fn of_each_literal(&self) -> Vec<TypeTrials> {
        let shown = self.choice.one_types(|_| true);
        (self.choice.types_in_order())
            .filter(|(_, _, types)| types.len() > 1)
            .map(|(place, generic, types)| {
                let in_order = (types.into_iter())
                    .map(|ty| self.trying(generic, ty, shown.clone()))
                    .collect();
                TypeTrials::new(place, in_order)
            })
            .collect()
    }

    fn trying(
        &self,
        tried: GenericId,
        ty: Type,
        mut one_types: FxHashMap<GenericId, Type>,
    ) -> SuggestedScheme {
        let is_parameter = self.signature.a_parameter_mentions(tried);
        let left_open = (self.signature).literals(|generic| generic != tried || is_parameter);
        let unfit_floats = if is_parameter {
            self.choice.floats_unfit_for(tried, &ty)
        } else {
            Vec::new()
        };
        one_types.insert(tried, ty);
        (self.signature.giving(one_types, left_open)).meeting_unfit_floats(unfit_floats)
    }
}
