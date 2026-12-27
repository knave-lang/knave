use crate::diagnostic::Diagnostics;

#[derive(Default)]
pub struct ReturnedTemporaryBorrows {
    pub of_moved_parts: Diagnostics,
    pub of_other_parts: Diagnostics,
}
