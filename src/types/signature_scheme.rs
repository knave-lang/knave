use super::ty::Scheme;
use crate::diagnostic::{Diagnostic, Diagnostics};

pub(super) struct SignatureScheme {
    scheme: Scheme,
    unheld: Option<Diagnostic>,
    lent: Option<Diagnostic>,
}

impl SignatureScheme {
    pub(super) fn held(scheme: Scheme) -> Self {
        Self {
            scheme,
            unheld: None,
            lent: None,
        }
    }

    pub(super) fn with_unheld(scheme: Scheme, unheld: Diagnostic) -> Self {
        Self {
            scheme,
            unheld: Some(unheld),
            lent: None,
        }
    }

    pub(super) fn with_lent(self, lent: Option<Diagnostic>) -> Self {
        Self { lent, ..self }
    }

    pub(super) fn reported_into(self, diagnostics: &mut Diagnostics) -> Scheme {
        for problem in self.unheld.into_iter().chain(self.lent) {
            diagnostics.push(problem);
        }
        self.scheme
    }
}
