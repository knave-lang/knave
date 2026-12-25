use std::rc::Rc;

use super::closure_comparison::ClosureComparison;
use super::closure_identity::ClosureIdentity;
use crate::core::{BindingId, PairPosition};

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

    pub fn conflict_with(
        &self,
        other: &Self,
    ) -> Option<(ClosureIdentity<'p>, ClosureIdentity<'p>)> {
        match (self, other) {
            (Self::Function(identity), Self::Function(other)) => (ClosureComparison::default()
                .finds_conflict(identity, other))
            .then(|| (identity.clone(), other.clone())),
            (Self::Holder(owner, parts), Self::Holder(..)) => (parts.iter())
                .zip(other.parts_of(*owner))
                .find_map(|(part, other)| part.conflict_with(other)),
            _ => None,
        }
    }

    pub fn joined(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Unknown, known) | (known, Self::Unknown) => known.clone(),
            (Self::Function(identity), Self::Function(other)) => {
                Self::Function(ClosureComparison::default().joined(identity, other))
            }
            (Self::Holder(owner, parts), Self::Holder(..)) => {
                Self::merged(*owner, [parts, other.parts_of(*owner)], Self::joined)
            }
            _ => self.clone(),
        }
    }

    pub fn agreed_with(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Function(identity), Self::Function(other))
                if !ClosureComparison::default().finds_conflict(identity, other) =>
            {
                Self::Function(ClosureComparison::default().joined(identity, other))
            }
            (Self::Holder(owner, parts), Self::Holder(..)) => {
                Self::merged(*owner, [parts, other.parts_of(*owner)], Self::agreed_with)
            }
            _ => Self::Unknown,
        }
    }

    fn merged(
        owner: BindingId,
        [parts, others]: [&[Self]; 2],
        merge: fn(&Self, &Self) -> Self,
    ) -> Self {
        let pairs = parts.iter().zip(others);
        Self::holder(
            owner,
            pairs.map(|(part, other)| merge(part, other)).collect(),
        )
    }
}
