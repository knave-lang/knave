use rustc_hash::FxHashSet;

use super::move_problem::MoveProblem;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub enum PendingDiagnostic {
    Final(MoveProblem),
    BorrowOffered {
        offered: Diagnostic,
        owned: Diagnostic,
        bound: BindingId,
        moved: Span,
    },
}

impl From<Diagnostic> for PendingDiagnostic {
    fn from(diagnostic: Diagnostic) -> Self {
        Self::Final(MoveProblem {
            diagnostic,
            moved: None,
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
            },
        }
    }
}
