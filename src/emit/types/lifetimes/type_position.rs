use super::lifetime_scope::LifetimeScope;
use crate::ownership::ResultTie;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) enum TypePosition {
    Signature,
    StaticResult,
    Value,
}

impl TypePosition {
    const STATIC_LIFETIME: &'static str = "'static";

    pub(in crate::emit) fn of_result(tie: ResultTie) -> Self {
        match tie {
            ResultTie::NamedLifetime | ResultTie::LentParameter => Self::Signature,
            ResultTie::Untied => Self::StaticResult,
        }
    }

    pub(in crate::emit) fn of_closure_parameter(enclosing_lifetime: Option<&str>) -> Self {
        match enclosing_lifetime {
            Some(_) => Self::Value,
            None => Self::StaticResult,
        }
    }

    pub(in crate::emit) fn inner(self) -> Self {
        match self {
            Self::StaticResult => Self::StaticResult,
            Self::Signature | Self::Value => Self::Value,
        }
    }

    pub(super) fn elided_name(self, scope: &LifetimeScope) -> Option<String> {
        match self {
            Self::StaticResult => Some(Self::STATIC_LIFETIME.to_string()),
            Self::Signature | Self::Value => scope.elided.clone(),
        }
    }
}
