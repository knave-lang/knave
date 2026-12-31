use crate::core::BindingArena;
use crate::diagnostic::Diagnostics;
use crate::types::declarations::Declarations;
use crate::types::facts::TypingRecords;
use crate::types::passing::ParameterCallRequest;
use crate::types::ty::TypeDisplay;

pub(in crate::types) struct ProgramEndSources<'a> {
    pub(in crate::types) declarations: &'a Declarations,
    pub(in crate::types) bindings: &'a BindingArena,
    pub(in crate::types) display: TypeDisplay<'a>,
    pub(in crate::types) records: &'a mut TypingRecords,
    pub(in crate::types) diagnostics: &'a mut Diagnostics,
    pub(in crate::types) label_requests: &'a mut Vec<ParameterCallRequest>,
}
