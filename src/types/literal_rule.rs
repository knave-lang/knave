use super::literal_defaults::LiteralDefaults;
use super::literal_parameters::LiteralParameters;

#[derive(Clone, Default)]
pub struct LiteralRule {
    defaults: LiteralDefaults,
    parameters: LiteralParameters,
}

impl LiteralRule {
    pub fn defaulting(defaults: LiteralDefaults) -> Self {
        Self {
            defaults,
            parameters: LiteralParameters::Default,
        }
    }

    pub(super) fn defaults(&self) -> &LiteralDefaults {
        &self.defaults
    }

    pub(super) fn parameters(&self) -> LiteralParameters {
        self.parameters
    }
}
