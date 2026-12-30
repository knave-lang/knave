use crate::types::typed::{TypedExpr, TypedPattern};

#[derive(Clone, Copy)]
pub enum LocalSource<'v> {
    Value(&'v TypedExpr),
    Matched(&'v TypedExpr, &'v TypedPattern),
}
