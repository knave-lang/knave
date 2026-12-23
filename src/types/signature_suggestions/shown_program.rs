use super::lazy_literal_flow::LazyLiteralFlow;
use super::signature_judge::SignatureJudge;
use crate::types::display::TypeDisplay;
use crate::types::open_literals::OpenProgram;

#[derive(Clone, Copy)]
pub(in crate::types) struct ShownProgram<'a> {
    pub(in crate::types) latest: OpenProgram<'a>,
    pub(in crate::types) unpinned: OpenProgram<'a>,
    pub(in crate::types) unpinned_flow: &'a LazyLiteralFlow<'a>,
    pub(in crate::types) display: &'a TypeDisplay<'a>,
    pub(in crate::types) judge: &'a dyn SignatureJudge,
}
