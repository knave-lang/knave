use super::argument_role::ArgumentRole;
use super::fragment::{Code, Precedence};
use crate::types::Type;

pub(super) struct ChangedCode {
    code: Code,
    is_reference: bool,
}

impl ChangedCode {
    pub(super) fn of_value(code: Code, ty: &Type) -> Self {
        Self {
            code,
            is_reference: matches!(ty, Type::Mut(..)),
        }
    }

    pub(super) fn lent_by(self, getter: &str) -> Self {
        let call = vec![
            Code::atom(format!("{getter}(")),
            self.reference(),
            Code::atom(")"),
        ];
        Self {
            code: Code::joined(call, Precedence::Atom),
            is_reference: true,
        }
    }

    pub(super) fn member(self, name: impl std::fmt::Display) -> Self {
        let member = vec![self.code, Code::atom(format!(".{name}"))];
        Self {
            code: Code::joined_outside_delimiters(member, Precedence::Atom),
            is_reference: false,
        }
    }

    pub(super) fn in_role(self, role: ArgumentRole) -> Code {
        match role {
            ArgumentRole::Receiver | ArgumentRole::FieldOwner | ArgumentRole::IndexReceiver => {
                self.code
            }
            ArgumentRole::MutPlace if self.is_reference => Self::prefixed("*", self.code),
            ArgumentRole::MutPlace => self.code,
            _ => self.reference(),
        }
    }

    pub(super) fn reference(self) -> Code {
        if self.is_reference {
            self.code
        } else {
            Self::prefixed("&mut ", self.code)
        }
    }

    fn prefixed(prefix: &str, code: Code) -> Code {
        Code::joined_outside_delimiters(vec![Code::atom(prefix), code], Precedence::Prefix)
    }
}
