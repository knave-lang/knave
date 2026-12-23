use super::destructor_moves::DestructorMove;
use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub struct DestructorMoveReports {
    decided: Diagnostics,
    undecided: Diagnostics,
}

impl DestructorMoveReports {
    pub fn add(&mut self, moves: Vec<DestructorMove<'_>>) {
        for found in moves {
            let reports = if found.is_decided() {
                &mut self.decided
            } else {
                &mut self.undecided
            };
            reports.push(found.into_diagnostic());
        }
    }

    pub fn into_decided(self) -> Diagnostics {
        self.decided
    }

    pub fn into_all(mut self) -> Diagnostics {
        self.decided.extend(self.undecided);
        self.decided
    }

    pub fn all(&self) -> impl Iterator<Item = &Diagnostic> {
        self.decided.into_iter().chain(&self.undecided)
    }
}
