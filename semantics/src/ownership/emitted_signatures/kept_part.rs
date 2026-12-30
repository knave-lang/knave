use crate::types::TypedExpr;

pub enum KeptPart<'e> {
    Whole,
    NamedBy(&'e TypedExpr),
}
