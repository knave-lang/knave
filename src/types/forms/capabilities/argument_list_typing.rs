use super::{
    BorrowedStringViews, CalleePassings, ChildTyping, ClosureArguments, CopiedOptions,
    FunctionValues, GuidedChildTyping, IteratedArguments, MismatchReports, ParameterSharing,
    PlaceReads, ShallowResolution, SharedPassingRules, TypeFitting, UnknownResolution,
};

pub(in crate::types) trait ArgumentListTyping:
    ChildTyping
    + GuidedChildTyping
    + ClosureArguments
    + FunctionValues
    + IteratedArguments
    + CopiedOptions
    + CalleePassings
    + MismatchReports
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
        + GuidedChildTyping
        + ClosureArguments
        + FunctionValues
        + IteratedArguments
        + CopiedOptions
        + CalleePassings
        + MismatchReports
        + ParameterSharing
        + SharedPassingRules
        + BorrowedStringViews
        + TypeFitting
        + PlaceReads
        + ShallowResolution
        + UnknownResolution
{
}
