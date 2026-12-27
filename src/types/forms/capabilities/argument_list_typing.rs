use super::{
    BorrowedStringViews, CalleePassings, ChangeNotes, ChangedParameters, ChildTyping,
    ClosureArguments, CopiedOptions, ExpectedChildTyping, FunctionValues, IteratedArguments,
    Obligations, ParameterSharing, PendingBorrows, PlaceReads, ShallowResolution,
    SharedPassingRules, TypeFitting, UnknownResolution,
};

pub(in crate::types) trait ArgumentListTyping:
    ChildTyping
    + ExpectedChildTyping
    + ClosureArguments
    + FunctionValues
    + IteratedArguments
    + CopiedOptions
    + CalleePassings
    + ChangeNotes
    + ChangedParameters
    + Obligations
    + ParameterSharing
    + PendingBorrows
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
        + CopiedOptions
        + CalleePassings
        + ChangeNotes
        + ChangedParameters
        + Obligations
        + ParameterSharing
        + PendingBorrows
        + SharedPassingRules
        + BorrowedStringViews
        + TypeFitting
        + PlaceReads
        + ShallowResolution
        + UnknownResolution
{
}
