use std::rc::Rc;

use super::copy::InferredCopies;
use super::field_copies::CopyPlan;
use super::literal_defaults::LiteralDefaults;
use super::literal_parameters::LiteralParameters;
use super::literal_state::LiteralState;
use super::pinning::InstantiationReport;
use super::typed::TypedProgram;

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
            copies: typed.ownership.field_copies.plan(),
        }
    }

    pub(super) fn copies(&self) -> Rc<CopyPlan> {
        Rc::clone(&self.copies)
    }

    pub(super) fn literal_state(&self, inferred_copies: &InferredCopies) -> LiteralState {
        LiteralState::new(
            self.literal_defaults.clone(),
            inferred_copies.clone(),
            self.literal_parameters,
        )
    }
}
