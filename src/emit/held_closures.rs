use super::closure_hold::ClosureHold;
use crate::types::Type;

#[derive(Clone)]
pub(super) enum HeldClosures {
    None,
    Closure(ClosureHold),
    Borrowed(Box<HeldClosures>),
    Parts(Vec<HeldClosures>),
}

impl HeldClosures {
    pub(super) fn all(ty: &Type, hold: ClosureHold) -> Self {
        match ty {
            Type::Function(..) => Self::Closure(hold),
            Type::Named(_, parts) => {
                Self::Parts(parts.iter().map(|part| Self::all(part, hold)).collect())
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                Self::Borrowed(Box::new(Self::all(inner, hold)))
            }
            Type::Var(_) | Type::Generic(_) | Type::Primitive(_) | Type::TraitObject(_) => {
                Self::None
            }
        }
    }

    pub(super) fn joined(&self, found: &Self) -> Self {
        match (self, found) {
            (Self::None, _) => found.clone(),
            (Self::Closure(known), Self::Closure(found)) => Self::Closure(*known.max(found)),
            (Self::Borrowed(known), _) => Self::Borrowed(Box::new(known.joined(found.referent()))),
            (_, Self::Borrowed(found)) => self.joined(found),
            (Self::Parts(known), Self::Parts(found)) => Self::Parts(Self::join_each(known, found)),
            _ => self.clone(),
        }
    }

    pub(super) fn referent(&self) -> &Self {
        match self {
            Self::Borrowed(inner) => inner,
            _ => self,
        }
    }

    pub(super) fn parts(&self) -> &[Self] {
        match self.referent() {
            Self::Parts(parts) => parts,
            _ => &[],
        }
    }

    pub(super) fn moved_whole(self) -> Self {
        match self {
            Self::Closure(_) => self,
            _ => self.borrowed(),
        }
    }

    pub(super) fn borrowed(self) -> Self {
        match self {
            Self::None => Self::None,
            Self::Closure(hold) => Self::Closure(hold.enclosed()),
            Self::Borrowed(inner) => Self::Borrowed(Box::new(inner.borrowed())),
            Self::Parts(parts) => Self::Parts(parts.into_iter().map(Self::borrowed).collect()),
        }
    }

    pub(super) fn taken_out(self) -> Self {
        match self {
            Self::Closure(hold) => Self::Closure(hold.taken_out()),
            _ => self,
        }
    }

    fn join_each(known: &[Self], found: &[Self]) -> Vec<Self> {
        (known.iter().zip(found))
            .map(|(known, found)| known.joined(found))
            .collect()
    }
}
