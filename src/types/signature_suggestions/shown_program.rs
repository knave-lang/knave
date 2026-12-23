use super::lazy_literal_flow::LazyLiteralFlow;
use super::refusals::Refusals;
use crate::types::display::TypeDisplay;
use crate::types::open_literals::OpenProgram;

#[derive(Clone, Copy)]
pub(in crate::types) struct ShownProgram<'a> {
    pub(in crate::types) latest: OpenProgram<'a>,
    pub(in crate::types) unpinned: OpenProgram<'a>,
    pub(in crate::types) unpinned_flow: &'a LazyLiteralFlow<'a>,
    pub(in crate::types) display: &'a TypeDisplay<'a>,
    pub(in crate::types) refusals: &'a Refusals,
}
