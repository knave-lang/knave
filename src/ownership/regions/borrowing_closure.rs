use crate::types::{Type, TypedLambda};

pub(super) struct BorrowingClosure<'e> {
    pub lambda: &'e TypedLambda,
    pub ty: &'e Type,
}
