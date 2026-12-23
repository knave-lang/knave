use crate::types::TypeVar;
use crate::types::open_literals::LiteralKind;

pub(in crate::types) trait LiteralKinds {
    fn literal_kind(&self, var: TypeVar) -> Option<LiteralKind>;
}
