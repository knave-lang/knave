use super::candidate_answer::CandidateAnswer;
use crate::types::ty::{Bound, Type};

pub struct OpenAnswer<Known> {
    known: Known,
}

impl<Known: Fn(&Type) -> Option<bool>> OpenAnswer<Known> {
    pub fn new(known: Known) -> Self {
        Self { known }
    }
}

impl<Known: Fn(&Type) -> Option<bool>> CandidateAnswer for OpenAnswer<Known> {
    fn answer(&self, candidate: &Type, _required: &Bound) -> Option<bool> {
        match candidate {
            Type::Var(_) => Some(true),
            _ => (self.known)(candidate),
        }
    }

    fn accepts_an_undecided_row(&self) -> bool {
        true
    }
}
