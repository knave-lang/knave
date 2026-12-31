use crate::ownership::MatchedOwners;
use crate::types::TypedExpr;

pub enum AdmittedOwners<'r> {
    Every,
    OfAMatch(MatchedOwners<'r>),
}

impl AdmittedOwners<'_> {
    pub fn include(&self, temporary: &TypedExpr) -> bool {
        match self {
            Self::Every => true,
            Self::OfAMatch(owners) => owners.include(temporary),
        }
    }
}
