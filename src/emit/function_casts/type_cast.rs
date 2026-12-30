use crate::emit::atomic_code::AtomicCode;
use crate::emit::fragment::{Code, Precedence};
use crate::emit::types::{RustTypes, TypePosition};
use crate::types::Type;

pub(in crate::emit) struct TypeCast<'t> {
    types: RustTypes<'t>,
}

impl<'t> TypeCast<'t> {
    pub(in crate::emit) fn new(types: RustTypes<'t>) -> Self {
        Self { types }
    }

    pub(in crate::emit) fn of(&self, value: Code, ty: &Type) -> Code {
        let ty = self.types.show(ty, TypePosition::Value);
        Code::joined_outside_delimiters(
            vec![AtomicCode::of(value), Code::atom(format!(" as {ty}"))],
            Precedence::Operator,
        )
    }
}
