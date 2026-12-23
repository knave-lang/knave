use crate::types::{Type, TypedDefinition, TypedLambda};

pub(super) struct BorrowingClosure<'e> {
    pub lambda: &'e TypedLambda,
    pub ty: &'e Type,
}

pub(super) struct CoveredDefinition<'e> {
    pub definition: &'e TypedDefinition,
    pub closures: Vec<BorrowingClosure<'e>>,
}
