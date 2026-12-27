use super::local_borrow_in_run::LocalBorrowInRun;
use crate::diagnostic::{Diagnostic, Diagnostics};

pub struct ReturnedProblems<'p> {
    local_borrows: Vec<LocalBorrowInRun<'p>>,
    lent_borrows: Vec<Diagnostic>,
    fields_of_temporaries: Vec<Diagnostic>,
}

impl<'p> ReturnedProblems<'p> {
    pub(super) fn new(
        local_borrows: Vec<LocalBorrowInRun<'p>>,
        lent_borrows: Vec<Diagnostic>,
        fields_of_temporaries: Vec<Diagnostic>,
    ) -> Self {
        Self {
            local_borrows,
            lent_borrows,
            fields_of_temporaries,
        }
    }

    pub fn diagnostics(&self) -> Diagnostics {
        (self.local_borrows.iter())
            .map(|borrow| &borrow.diagnostic)
            .chain(&self.lent_borrows)
            .cloned()
            .collect()
    }

    pub fn fields_of_temporaries(&self) -> Diagnostics {
        self.fields_of_temporaries.iter().cloned().collect()
    }

    pub fn into_local_borrows(self) -> Vec<LocalBorrowInRun<'p>> {
        self.local_borrows
    }
}
