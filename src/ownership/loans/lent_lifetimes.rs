use crate::types::Lifetime;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LentLifetimes {
    None,
    Every,
    Only(Lifetime),
}

impl LentLifetimes {
    pub fn include(self, lifetime: Lifetime) -> bool {
        match self {
            Self::None => false,
            Self::Every => true,
            Self::Only(lent) => lent == lifetime,
        }
    }
}
