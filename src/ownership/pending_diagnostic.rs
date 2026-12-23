use rustc_hash::FxHashSet;

use super::move_problem::MoveProblem;
use super::moving_read::MovingRead;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub enum PendingDiagnostic {
    Final(MoveProblem),
    BorrowOffered {
        offered: Diagnostic,
        owned: Diagnostic,
        bound: BindingId,
        moved: MovingRead,
    },
}

impl From<Diagnostic> for PendingDiagnostic {
    fn from(diagnostic: Diagnostic) -> Self {
        Self::Final(MoveProblem {
            diagnostic,
            moved: None,
            is_decided: true,
        })
    }
}

impl PendingDiagnostic {
    pub fn settled(self, moved_names: &FxHashSet<BindingId>) -> MoveProblem {
        match self {
            Self::Final(problem) => problem,
            Self::BorrowOffered {
                offered,
                owned,
                bound,
                moved,
            } => MoveProblem {
                diagnostic: if moved_names.contains(&bound) {
                    owned
                } else {
                    offered
                },
                moved: Some(moved),
                is_decided: true,
            },
        }
    }
}
