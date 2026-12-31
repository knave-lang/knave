use crate::ownership::held_parts::HeldParts;
use crate::ownership::loan_slots::{CalleeSignatures, FieldReads};
use crate::types::owners::BuiltParts;
use crate::types::{DefinitionTable, TypedProgram};

pub struct CallbackTables<'p> {
    pub fields: FieldReads<'p>,
    pub held: HeldParts<'p>,
    pub signatures: CalleeSignatures<'p>,
    pub parts: BuiltParts<'p>,
}

impl<'p> CallbackTables<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            fields: FieldReads::new(program),
            held: HeldParts::new(program),
            signatures: CalleeSignatures::new(program),
            parts: BuiltParts::new(program, definitions),
        }
    }
}
