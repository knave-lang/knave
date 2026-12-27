use super::temporary_scope::TemporaryScope;
use crate::types::{TypedBlock, TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub struct CalledBody<'e> {
    pub closure: &'e TypedExpr,
    pub block: &'e TypedBlock,
    pub scope: TemporaryScope,
}

impl<'e> CalledBody<'e> {
    pub fn of(callee: &'e TypedExpr, scope: TemporaryScope) -> Option<Self> {
        let lambda = TypedLambda::inlinable_literal(callee)?;
        Some(Self {
            closure: callee,
            block: &lambda.body,
            scope,
        })
    }
}
