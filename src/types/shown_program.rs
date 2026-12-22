use super::display::TypeDisplay;
use super::pinning::InstantiationReport;
use super::typed::TypedProgram;

#[derive(Clone, Copy)]
pub(super) struct ShownProgram<'a> {
    pub(super) report: &'a InstantiationReport,
    pub(super) typed: &'a TypedProgram,
    pub(super) display: &'a TypeDisplay<'a>,
}
