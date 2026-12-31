#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassingDifference {
    Argument(usize, PassingAspect),
    CallOnlyInClause,
    ImpureClause,
    UnreadTemplate,
    UnreadClause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassingAspect {
    Use,
    Borrow,
    Receiver,
    Index,
    Dereference,
    Call,
    Operand,
}
