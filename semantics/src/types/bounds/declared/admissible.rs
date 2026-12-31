use crate::types::ty::Type;

#[derive(Debug, PartialEq)]
pub(in crate::types) enum Admissible {
    Unbounded,
    Open(Vec<Type>),
    Closed(Vec<Type>),
}
