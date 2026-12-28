use knave_expand::mangle::NameMangler;

use crate::types::GenericParam;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::emit) enum SelfNames {
    #[default]
    Keyword,
    Redeclared,
}

impl SelfNames {
    const KEYWORD: &'static str = "Self";
    const REDECLARED: &'static str = "Self_";

    pub(in crate::emit) fn declared_name(param: &GenericParam) -> String {
        NameMangler::type_name(&param.name)
    }

    pub(in crate::emit) fn redeclare(self, param: &GenericParam) -> bool {
        self == Self::Redeclared && Self::declared_name(param) == Self::KEYWORD
    }

    pub(in crate::emit) fn name_of(self, param: &GenericParam) -> String {
        if self.redeclare(param) {
            Self::REDECLARED.to_string()
        } else {
            Self::declared_name(param)
        }
    }

    pub(in crate::emit) fn associated(self, name: &str) -> String {
        format!("{}::{}", self.self_name(), NameMangler::type_name(name))
    }

    fn self_name(self) -> &'static str {
        match self {
            Self::Keyword => Self::KEYWORD,
            Self::Redeclared => Self::REDECLARED,
        }
    }
}
