use crate::diagnostic::Diagnostics;

#[derive(Default)]
pub struct ReturnedTemporaryBorrows {
    pub of_known_types: Diagnostics,
    pub of_open_types: Diagnostics,
}
