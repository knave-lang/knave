use super::ReturnedBorrows;
use super::reported_local_borrow::{DroppedStorage, ReportedLocalBorrow};
use crate::diagnostic::{DiagnosticCode, Diagnostics};
use crate::ownership::loans::LoanProblems;
use crate::types::{ProgramDefinitions, TypedExpr};

pub struct ReportedLocalBorrows<'p>(Vec<ReportedLocalBorrow<'p>>);

impl<'p> ReportedLocalBorrows<'p> {
    pub fn of(
        returned: &ReturnedBorrows<'p>,
        loans: &LoanProblems,
        refusals: &Diagnostics,
    ) -> Self {
        let mut borrows = Self::escaping(loans);
        let refuses_a_returned_borrow = (refusals.into_iter())
            .any(|refusal| refusal.code() == Some(&DiagnosticCode::LOCAL_BORROW));
        if refuses_a_returned_borrow {
            let definitions = ProgramDefinitions::new(returned.program).judged_of_user();
            borrows
                .0
                .extend(definitions.flat_map(|definition| returned.local_borrows(definition)));
        }
        borrows
    }

    fn escaping(loans: &LoanProblems) -> Self {
        let borrows = loans
            .escapes()
            .map(|(local, diagnostic)| ReportedLocalBorrow {
                dropped: DroppedStorage::Local(local),
                diagnostic: diagnostic.clone(),
            });
        Self(borrows.collect())
    }

    pub fn name_the_place(&self, value: &TypedExpr) -> bool {
        (value.place_root()).is_some_and(|root| {
            (self.0.iter()).any(
                |borrow| matches!(borrow.dropped, DroppedStorage::Local(local) if local == root),
            )
        })
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'p> IntoIterator for ReportedLocalBorrows<'p> {
    type Item = ReportedLocalBorrow<'p>;
    type IntoIter = std::vec::IntoIter<ReportedLocalBorrow<'p>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
