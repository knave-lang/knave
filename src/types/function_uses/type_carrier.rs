#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum TypeCarrier {
    Argument,
    CallResult,
    ValueParameter,
    ValueResult,
    Default,
}
