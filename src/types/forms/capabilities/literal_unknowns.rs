use crate::types::open_literals::WrittenNumber;
use crate::types::ty::Type;

pub(in crate::types) trait LiteralUnknowns {
    fn fresh_literal(&mut self, number: WrittenNumber) -> Type;
}
