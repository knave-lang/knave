use super::ty::{Bound, Type};
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct ObligationSite {
    pub span: Span,
}

pub struct Obligation {
    pub bound: Bound,
    pub implementor: Type,
    pub site: ObligationSite,
}

#[derive(Default)]
pub struct ObligationQueue {
    obligations: Vec<Obligation>,
}

impl ObligationQueue {
    pub fn defer(&mut self, obligation: Obligation) {
        self.obligations.push(obligation);
    }

    pub fn replace(&mut self, obligations: Vec<Obligation>) -> Vec<Obligation> {
        std::mem::replace(&mut self.obligations, obligations)
    }

    pub fn take(&mut self) -> Vec<Obligation> {
        std::mem::take(&mut self.obligations)
    }
}
