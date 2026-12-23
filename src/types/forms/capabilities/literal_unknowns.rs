use crate::types::open_literals::LiteralKind;
use crate::types::ty::Type;

pub(in crate::types) trait LiteralUnknowns {
    fn fresh_literal(&mut self, kind: LiteralKind) -> Type;
}
