use crate::types::LiteralDefaults;

#[derive(Clone, Default)]
pub struct DefaultingRule {
    pub literal_defaults: LiteralDefaults,
    pub default_literal_parameters: bool,
}
