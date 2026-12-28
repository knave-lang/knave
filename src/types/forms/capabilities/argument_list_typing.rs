use super::{
    BorrowedStringViews, CalleeParameterFacts, CalleePassings, ChildTyping, ClosureArguments,
    CopiedOptions, ExpectedChildTyping, FunctionCopying, FunctionValues, IteratedArguments,
    ParameterSharing, PlaceReads, ShallowResolution, SharedPassingRules, TypeFitting,
    UnknownResolution,
};

pub(in crate::types) trait ArgumentListTyping:
    ChildTyping
    + ExpectedChildTyping
    + ClosureArguments
    + FunctionValues
    + IteratedArguments
    + FunctionCopying
    + CalleeParameterFacts
    + CopiedOptions
    + CalleePassings
    + ParameterSharing
    + SharedPassingRules
    + BorrowedStringViews
    + TypeFitting
    + PlaceReads
    + ShallowResolution
    + UnknownResolution
{
}

impl<C> ArgumentListTyping for C where
    C: ChildTyping
        + ExpectedChildTyping
        + ClosureArguments
        + FunctionValues
        + IteratedArguments
        + FunctionCopying
        + CalleeParameterFacts
        + CopiedOptions
        + CalleePassings
        + ParameterSharing
        + SharedPassingRules
        + BorrowedStringViews
        + TypeFitting
        + PlaceReads
        + ShallowResolution
        + UnknownResolution
{
}
