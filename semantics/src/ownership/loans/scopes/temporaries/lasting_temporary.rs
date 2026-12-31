use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct LastingTemporary<'e> {
    pub value: &'e TypedExpr,
    pub storage: TemporaryStorage,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TemporaryStorage {
    Owner,
    Unnamed,
}
