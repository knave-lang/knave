use crate::diagnostic::Diagnostic;
use crate::types::collections::ArgumentSite;
use crate::types::ty::Type;

pub(in crate::types) trait BorrowedItemsExplanations {
    fn explain_borrowed_items(
        &self,
        site: &ArgumentSite<'_>,
        found: &Type,
        diagnostic: Diagnostic,
    ) -> Diagnostic;
}
