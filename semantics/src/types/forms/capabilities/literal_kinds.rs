use crate::types::TypeVar;
use crate::types::literal_kind::LiteralKind;

pub(in crate::types) trait LiteralKinds {
    fn literal_kind(&self, var: TypeVar) -> Option<LiteralKind>;
}
