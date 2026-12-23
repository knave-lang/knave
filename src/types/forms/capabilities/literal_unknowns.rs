use crate::types::ty::Type;
use crate::types::written_number::WrittenNumber;

pub(in crate::types) trait LiteralUnknowns {
    fn fresh_literal(&mut self, number: WrittenNumber) -> Type;
}
