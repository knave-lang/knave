use super::kept_by_result::KeptByResult;
use super::regions::Store;
use crate::types::{PassedCall, TemplateTies, Type, TypedExpr};

pub enum CalledSignature<'t> {
    Joined,
    Emitted(Type),
    Template(&'t Type),
}

impl CalledSignature<'_> {
    pub fn ty(&self) -> Option<&Type> {
        match self {
            Self::Joined => None,
            Self::Emitted(ty) => Some(ty),
            Self::Template(ty) => Some(ty),
        }
    }

    pub fn is_of_a_function(&self) -> bool {
        !matches!(self, Self::Template(_))
    }
}

pub trait CallTies {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies>;

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult;

    fn signature_of(&self, _callee: &TypedExpr) -> Option<CalledSignature<'_>> {
        None
    }

    fn stores(&self, _callee: &TypedExpr) -> Vec<Store> {
        Vec::new()
    }

    fn reborrows(&self, _callee: &TypedExpr, _position: usize) -> bool {
        true
    }

    fn reads_a_field(&self, _callee: &TypedExpr) -> bool {
        false
    }
}
