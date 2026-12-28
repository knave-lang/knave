use std::rc::Rc;

use crate::emit::fresh_lifetimes::FreshLifetimes;

#[derive(Clone, Default)]
pub(in crate::emit) enum HiddenBorrows {
    #[default]
    Unnamed,
    NamedInOpaqueTypes(Rc<FreshLifetimes>),
    NamedInSignature(Rc<FreshLifetimes>),
}

impl HiddenBorrows {
    pub(super) fn issue_for_opaque_type(&self) -> Option<String> {
        self.fresh().map(FreshLifetimes::issue)
    }

    pub(super) fn issue_for_function_type(&self) -> Option<String> {
        match self {
            Self::NamedInSignature(fresh) => Some(fresh.issue()),
            Self::Unnamed | Self::NamedInOpaqueTypes(_) => None,
        }
    }

    pub(super) fn taken(&self) -> Vec<String> {
        self.fresh().map(FreshLifetimes::taken).unwrap_or_default()
    }

    fn fresh(&self) -> Option<&FreshLifetimes> {
        match self {
            Self::Unnamed => None,
            Self::NamedInOpaqueTypes(fresh) | Self::NamedInSignature(fresh) => Some(fresh),
        }
    }
}
