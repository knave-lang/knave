use super::lent_lifetimes::LentLifetimes;
use crate::core::BindingId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LoanShape {
    Free,
    Reference(ReferenceLoan, Box<LoanShape>),
    Contained(Vec<LoanShape>),
    Declared(DeclaredShape),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReferenceLoan {
    Lent,
    Free,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeclaredShape {
    pub owner: BindingId,
    pub lent: LentLifetimes,
    pub arguments: Vec<LoanShape>,
}

impl LoanShape {
    pub fn reference(loan: ReferenceLoan, referent: Self) -> Self {
        if loan == ReferenceLoan::Free && referent.is_free() {
            Self::Free
        } else {
            Self::Reference(loan, Box::new(referent))
        }
    }

    pub fn contained(parts: Vec<Self>) -> Self {
        if parts.iter().all(Self::is_free) {
            Self::Free
        } else {
            Self::Contained(parts)
        }
    }

    pub fn declared(shape: DeclaredShape) -> Self {
        if shape.lent == LentLifetimes::None && shape.arguments.iter().all(Self::is_free) {
            Self::Free
        } else {
            Self::Declared(shape)
        }
    }

    pub fn is_free(&self) -> bool {
        matches!(self, Self::Free)
    }

    pub fn shifted(self, offset: isize) -> Option<Self> {
        let step = if offset < 0 {
            Self::referent
        } else {
            |shape| Some(Self::reference(ReferenceLoan::Free, shape))
        };
        (0..offset.unsigned_abs()).try_fold(self, |shape, _| step(shape))
    }

    fn referent(self) -> Option<Self> {
        match self {
            Self::Free => Some(Self::Free),
            Self::Reference(_, referent) => Some(*referent),
            Self::Contained(parts) => Self::referents(parts).map(Self::contained),
            Self::Declared(shape) if shape.lent == LentLifetimes::None => {
                Self::referents(shape.arguments).map(Self::contained)
            }
            Self::Declared(_) => None,
        }
    }

    fn referents(parts: Vec<Self>) -> Option<Vec<Self>> {
        parts.into_iter().map(Self::referent).collect()
    }

    pub fn nesting(&self) -> usize {
        1 + match self {
            Self::Free => 0,
            Self::Reference(_, referent) => referent.nesting(),
            Self::Contained(parts) => Self::deepest_nesting(parts),
            Self::Declared(shape) => Self::deepest_nesting(&shape.arguments),
        }
    }

    fn deepest_nesting(parts: &[Self]) -> usize {
        parts.iter().map(Self::nesting).max().unwrap_or_default()
    }
}
