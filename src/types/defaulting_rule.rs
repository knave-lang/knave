use std::rc::Rc;

use super::field_copies::CopyPlan;
use super::literal_defaults::LiteralDefaults;
use super::literal_parameters::LiteralParameters;
use super::pinning::InstantiationReport;
use super::typed::TypedProgram;

#[derive(Clone, Default)]
pub struct DefaultingRule {
    pub(super) literal_defaults: LiteralDefaults,
    pub(super) literal_parameters: LiteralParameters,
    pub(super) copies: Rc<CopyPlan>,
}

impl DefaultingRule {
    pub fn after(instantiations: &InstantiationReport, typed: &TypedProgram) -> Self {
        Self {
            literal_defaults: LiteralDefaults::of(instantiations, typed),
            literal_parameters: LiteralParameters::Default,
            copies: typed.ownership.field_copies.plan(),
        }
    }
}
