use crate::types::ty::{Bound, Type};

pub trait CandidateAnswer {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool>;
}

impl<F: Fn(&Type, &Bound) -> Option<bool>> CandidateAnswer for F {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool> {
        self(candidate, required)
    }
}
