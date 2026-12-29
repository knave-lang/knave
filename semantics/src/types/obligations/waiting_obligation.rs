use super::obligation::Obligation;
use crate::types::literal_kind::LiteralKind;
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
