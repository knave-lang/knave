use super::ty::Scheme;
use crate::diagnostic::{Diagnostic, Diagnostics};

pub(super) struct SignatureScheme {
    scheme: Scheme,
    unheld: Option<Diagnostic>,
    lent_problem: Option<Diagnostic>,
}

impl SignatureScheme {
    pub(super) fn held(scheme: Scheme) -> Self {
        Self {
            scheme,
            unheld: None,
            lent_problem: None,
        }
    }

    pub(super) fn with_unheld(scheme: Scheme, unheld: Diagnostic) -> Self {
        Self {
            scheme,
            unheld: Some(unheld),
            lent_problem: None,
        }
    }

    pub(super) fn with_lent_problem(self, lent_problem: Option<Diagnostic>) -> Self {
        Self {
            lent_problem,
            ..self
        }
    }

    pub(super) fn reported_into(self, diagnostics: &mut Diagnostics) -> Scheme {
        for problem in self.unheld.into_iter().chain(self.lent_problem) {
            diagnostics.push(problem);
        }
        self.scheme
    }
}
