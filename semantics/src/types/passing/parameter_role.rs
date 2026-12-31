#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParameterRole {
    FlowsToResult,
    FlowsThroughSharedArguments,
    HeldByResult,
    LeftOutOfResult,
    LendsContentAlone,
    HigherRanked,
    Reassigned,
    StoredValue,
    LookedUpKey,
    SharesFunctionArgument,
}
