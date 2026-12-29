use super::declarations::Declarations;
use super::display::TypeDisplay;
use super::passing::ParameterCallRequest;
use super::typing_records::TypingRecords;
use crate::core::BindingArena;
use crate::diagnostic::Diagnostics;

pub(super) struct ProgramEndSources<'a> {
    pub(super) declarations: &'a Declarations,
    pub(super) bindings: &'a BindingArena,
    pub(super) display: TypeDisplay<'a>,
    pub(super) records: &'a mut TypingRecords,
    pub(super) diagnostics: &'a mut Diagnostics,
    pub(super) label_requests: &'a mut Vec<ParameterCallRequest>,
}
