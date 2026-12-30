use crate::emit::atomic_code::AtomicCode;
use crate::emit::fragment::{Code, Precedence};

pub(super) struct TypeCast;

impl TypeCast {
    pub(super) fn of(value: Code, ty: &str) -> Code {
        Code::joined_outside_delimiters(
            vec![AtomicCode::of(value), Code::atom(format!(" as {ty}"))],
            Precedence::Operator,
        )
    }
}
