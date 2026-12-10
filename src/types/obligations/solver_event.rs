use crate::source::Span;
use crate::types::ty::{Bound, GenericId, Type};

pub(in crate::types) enum SolverEvent {
    MissingTrait {
        bound: Bound,
        implementor: Type,
        span: Span,
        shown_argument: Option<Type>,
    },
    StructuralUse {
        bound: Bound,
        implementor: Type,
        span: Span,
    },
    UnprovenBound {
        generic: GenericId,
        bound: Bound,
        span: Span,
    },
}
