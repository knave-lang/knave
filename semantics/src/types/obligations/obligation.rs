use crate::source::Span;
use crate::types::ty::{Bound, Type};

#[derive(Clone, Copy)]
pub struct ObligationSite {
    pub span: Span,
}

pub struct Obligation {
    pub bound: Bound,
    pub implementor: Type,
    pub site: ObligationSite,
}
