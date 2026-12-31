use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::ty::Scheme;

pub(in crate::types) struct SignatureScheme {
    scheme: Scheme,
    unheld: Option<Diagnostic>,
    lent_problem: Option<Diagnostic>,
}

impl SignatureScheme {
    pub(in crate::types) fn held(scheme: Scheme) -> Self {
        Self {
            scheme,
            unheld: None,
            lent_problem: None,
        }
    }

    pub(in crate::types) fn with_unheld(scheme: Scheme, unheld: Diagnostic) -> Self {
        Self {
            scheme,
            unheld: Some(unheld),
            lent_problem: None,
        }
    }

    pub(in crate::types) fn with_lent_problem(self, lent_problem: Option<Diagnostic>) -> Self {
        Self {
            lent_problem,
            ..self
        }
    }

    pub(in crate::types) fn reported_into(self, diagnostics: &mut Diagnostics) -> Scheme {
        for problem in self.unheld.into_iter().chain(self.lent_problem) {
            diagnostics.push(problem);
        }
        self.scheme
    }
}
