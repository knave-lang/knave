use super::destructor_moves::DestructorMove;
use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub struct PartMoveReports {
    decided: Diagnostics,
    undecided: Diagnostics,
}

impl PartMoveReports {
    pub fn add(&mut self, moves: Vec<DestructorMove<'_>>) {
        for found in moves {
            if found.is_decided() {
                self.decided.push(found.into_diagnostic());
            } else {
                self.add_undecided(found.into_diagnostic());
            }
        }
    }

    pub fn add_undecided(&mut self, diagnostic: Diagnostic) {
        self.undecided.push(diagnostic);
    }

    pub fn into_decided(self) -> Diagnostics {
        self.decided
    }

    pub fn into_all(mut self) -> Diagnostics {
        self.decided.extend(self.undecided);
        self.decided
    }
}
