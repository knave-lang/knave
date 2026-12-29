use crate::source::Span;
use crate::types::ty::{Bound, Type};

pub(in crate::types) struct MissingTrait<'b> {
    pub(in crate::types) bound: &'b Bound,
    pub(in crate::types) implementor: &'b Type,
    pub(in crate::types) span: Span,
    pub(in crate::types) shown_argument: Option<Type>,
}
