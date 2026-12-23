use crate::types::ty::{Bound, Type};

pub trait CandidateAnswer {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool>;

    fn accepts_an_undecided_row(&self) -> bool {
        false
    }
}

impl<F: Fn(&Type, &Bound) -> Option<bool>> CandidateAnswer for F {
    fn answer(&self, candidate: &Type, required: &Bound) -> Option<bool> {
        self(candidate, required)
    }
}
