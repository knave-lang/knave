use std::rc::Rc;

use crate::types::field_copies::CopyPlan;
use crate::types::instantiation::InstantiationReport;
use crate::types::literals::{LiteralDefaults, LiteralParameters, LiteralState};
use crate::types::traits::InferredCopies;
use crate::types::typed::TypedProgram;

#[derive(Clone, Default)]
pub struct InheritedRules {
    literal_defaults: LiteralDefaults,
    literal_parameters: LiteralParameters,
    copies: Rc<CopyPlan>,
}

impl InheritedRules {
    pub fn after(instantiations: &InstantiationReport, typed: &TypedProgram) -> Self {
        Self {
            literal_defaults: LiteralDefaults::of(instantiations, typed),
            literal_parameters: LiteralParameters::Default,
            ..Self::default()
        }
    }

    pub fn of_copies_in(typed: &TypedProgram) -> Self {
        Self {
            copies: typed.ownership.field_copies.plan(),
            ..Self::default()
        }
    }

    pub fn joined_by_copies_of(&self, known: &Self) -> Option<Self> {
        (known.copies.extends(&self.copies)).then(|| Self {
            copies: Rc::clone(&known.copies),
            ..self.clone()
        })
    }

    pub(in crate::types) fn copies(&self) -> Rc<CopyPlan> {
        Rc::clone(&self.copies)
    }

    pub(in crate::types) fn literal_state(&self, inferred_copies: &InferredCopies) -> LiteralState {
        LiteralState::new(
            self.literal_defaults.clone(),
            inferred_copies.clone(),
            self.literal_parameters,
        )
    }
}
