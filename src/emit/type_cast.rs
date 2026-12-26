use super::fragment::{Code, Precedence};

pub(super) struct TypeCast;

impl TypeCast {
    pub(super) fn of(value: Code, ty: &str) -> Code {
        let value = match value.precedence {
            Precedence::Atom | Precedence::Prefix => value,
            Precedence::Operator | Precedence::Block => value.parenthesized(),
        };
        Code::joined_outside_delimiters(
            vec![value, Code::atom(format!(" as {ty}"))],
            Precedence::Operator,
        )
    }
}
