use crate::diagnostic::Diagnostics;

#[derive(Default)]
pub struct ReturnedTemporaryBorrows {
    pub of_every_call: Diagnostics,
    pub of_some_calls: Diagnostics,
}
