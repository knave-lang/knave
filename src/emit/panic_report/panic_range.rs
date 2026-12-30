use std::ops::Range;

use super::panic_kinds::PanicKinds;

#[derive(Debug, PartialEq, Eq)]
pub struct PanicRange {
    pub range: Range<usize>,
    pub kinds: PanicKinds,
}
