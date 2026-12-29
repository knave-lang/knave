use std::rc::Rc;

use super::closure_identity::ClosureIdentity;
use crate::core::{BindingId, PairPosition};
use crate::ownership::regions::UserRust;

#[derive(Clone)]
pub enum ClosureShape<'p> {
    Unknown,
    Function(ClosureIdentity<'p>),
    Holder(BindingId, Rc<[ClosureShape<'p>]>),
}

impl<'p> ClosureShape<'p> {
    pub fn holder(owner: BindingId, parts: Vec<Self>) -> Self {
        if parts.iter().any(Self::is_known) {
            Self::Holder(owner, parts.into())
        } else {
            Self::Unknown
        }
    }

    pub fn settled(self, user_rust: UserRust<'_>) -> Self {
        match self {
            Self::Holder(owner, _) if user_rust.names_type(owner) => Self::Unknown,
            Self::Holder(owner, parts) => {
                let parts = parts.iter().map(|part| part.clone().settled(user_rust));
                Self::holder(owner, parts.collect())
            }
            shape => shape,
        }
    }

    pub fn copied_out(self) -> Self {
        match self {
            Self::Function(ClosureIdentity::BorrowedFunction) => {
                Self::Function(ClosureIdentity::FunctionPointer)
            }
            shape => shape,
        }
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown)
    }

    pub fn parts_of(&self, owner: BindingId) -> &[Self] {
        match self {
            Self::Holder(holder, parts) if *holder == owner => parts,
            _ => &[],
        }
    }

    pub fn part_at(&self, position: PairPosition) -> Self {
        match self {
            Self::Holder(_, parts) => position.part_of(parts).cloned().unwrap_or(Self::Unknown),
            _ => Self::Unknown,
        }
    }

    pub fn function(&self) -> Option<&ClosureIdentity<'p>> {
        match self {
            Self::Function(identity) => Some(identity),
            _ => None,
        }
    }
}
