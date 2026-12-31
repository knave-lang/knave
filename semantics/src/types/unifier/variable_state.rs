use super::literal_demand::LiteralDemand;
use super::variable_bounds::VariableBounds;
use super::variable_link::VariableLink;

#[derive(Default)]
pub(in crate::types) struct VariableState {
    pub(in crate::types) link: VariableLink,
    pub(in crate::types) literal: LiteralDemand,
    pub(in crate::types) bounds: VariableBounds,
}
