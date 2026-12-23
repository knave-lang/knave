use rustc_hash::FxHashSet;

use super::display::TypeDisplay;
use super::lazy_literal_flow::LazyLiteralFlow;
use super::open_program::OpenProgram;
use crate::core::BindingId;

#[derive(Clone, Copy)]
pub(super) struct ShownProgram<'a> {
    pub(super) latest: OpenProgram<'a>,
    pub(super) unpinned: OpenProgram<'a>,
    pub(super) unpinned_flow: &'a LazyLiteralFlow<'a>,
    pub(super) display: &'a TypeDisplay<'a>,
    pub(super) refused: &'a FxHashSet<BindingId>,
}
