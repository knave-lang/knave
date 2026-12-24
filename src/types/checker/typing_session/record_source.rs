use super::TypingSession;
use crate::types::RustTypeTable;
use crate::types::definition_order::DefinitionOrder;
use crate::types::sources::RecordSource;
use crate::types::structural_uses::StructuralUses;
use crate::types::templates::TemplateBorrows;
use crate::types::typing_records::TypingRecords;

impl RecordSource for TypingSession<'_> {
    fn records(&self) -> &TypingRecords {
        self.records
    }

    fn records_mut(&mut self) -> &mut TypingRecords {
        self.records
    }

    fn templates_beside_rust_types(&mut self) -> (&mut TemplateBorrows, &RustTypeTable) {
        let rust_types = &self.declarations.types().rust_types;
        (&mut self.records.template_borrows, rust_types)
    }

    fn structural_uses_beside_order(&mut self) -> (&mut StructuralUses, &DefinitionOrder) {
        (&mut self.records.structural_uses, &self.schemes.order)
    }
}
