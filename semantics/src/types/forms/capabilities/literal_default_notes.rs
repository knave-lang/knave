use crate::diagnostic::Diagnostic;
use crate::types::passing::ParameterSlot;

pub(in crate::types) trait LiteralDefaultNotes {
    fn note_literal_default(&mut self, slot: ParameterSlot, diagnostic: Diagnostic) -> Diagnostic;
}
