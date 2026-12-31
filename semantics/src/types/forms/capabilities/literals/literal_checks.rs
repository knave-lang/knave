use crate::types::ty::Type;

pub(in crate::types) trait LiteralChecks {
    fn is_literal(&self, value: &Type) -> bool;
}
