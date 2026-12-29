use super::TypingSession;
use crate::types::access::RecordAccess;
use crate::types::declarations::Declarations;
use crate::types::definition_order::DefinitionOrder;
use crate::types::structural_uses::StructuralUses;
use crate::types::templates::TemplateBorrows;
use crate::types::typing_records::TypingRecords;

impl RecordAccess for TypingSession<'_> {
    fn records(&self) -> &TypingRecords {
        self.records
    }

    fn records_mut(&mut self) -> &mut TypingRecords {
        self.records
    }

    fn templates_beside_declarations(&mut self) -> (&mut TemplateBorrows, &Declarations) {
        (&mut self.records.templates.borrows, self.declarations)
    }

    fn structural_uses_beside_order(&mut self) -> (&mut StructuralUses, &DefinitionOrder) {
        (&mut self.records.structural_uses, &self.schemes.order)
    }
}
