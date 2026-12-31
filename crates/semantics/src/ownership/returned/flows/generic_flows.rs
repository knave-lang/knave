use super::borrow_path::BorrowPath;
use super::generic_flow::GenericFlow;
use crate::ownership::regions::UserRust;
use crate::types::{DefinitionTable, PassedCall, TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
pub struct GenericFlows<'p> {
    definitions: &'p DefinitionTable<'p>,
    path: BorrowPath<'p>,
    user_rust: UserRust<'p>,
}

impl<'p> GenericFlows<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            definitions,
            path: BorrowPath::new(program),
            user_rust: UserRust::of(program),
        }
    }

    pub fn through(&self, callee: &TypedExpr) -> Option<GenericFlow<'p>> {
        let definition = self.definitions.called_definition(callee)?;
        GenericFlow::through(definition, self.path)
    }

    pub fn given_back_whole(&self, call: PassedCall<'p>) -> Vec<&'p TypedExpr> {
        if self.user_rust.implements(call.callee) {
            return Vec::new();
        }
        (self.through(call.callee)).map_or_else(Vec::new, |flow| flow.given_back_whole(call))
    }
}
