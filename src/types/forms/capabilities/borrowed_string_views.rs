use crate::diagnostic::Diagnostic;
use crate::types::typed::TypedArgument;

pub(in crate::types) trait BorrowedStringViews {
    fn view_borrowed_strings_beside_views(
        &mut self,
        positions: impl Iterator<Item = usize> + Clone,
        arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic>;
}
