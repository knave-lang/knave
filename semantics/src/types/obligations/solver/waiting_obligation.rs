use crate::types::literals::LiteralKind;
use crate::types::obligations::Obligation;
use crate::types::ty::TypeVar;

pub struct WaitingObligation {
    pub obligation: Obligation,
    pub open: Vec<OpenVariable>,
}

#[derive(PartialEq, Eq)]
pub struct OpenVariable {
    pub var: TypeVar,
    pub literal: Option<LiteralKind>,
}
