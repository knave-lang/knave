use super::constructor_tag::ConstructorTag;
use crate::core::Literal;

pub(in crate::types::patterns::coverage) enum ColumnHead<'p> {
    Any,
    Constructor(ConstructorTag),
    Literal(&'p Literal),
}
