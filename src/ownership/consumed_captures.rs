use super::captured_reads::CapturedReads;
use super::moves::MoveChecker;
use super::stored_definitions::StoredDefinitions;
use crate::types::{TypedLambda, TypedProgram};

pub struct ConsumedCaptures<'p> {
    program: &'p TypedProgram,
    stored_definitions: StoredDefinitions,
}

impl<'p> ConsumedCaptures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            stored_definitions: StoredDefinitions::default(),
        }
    }

    pub fn any_in(&self, closure: &TypedLambda) -> bool {
        let moved = MoveChecker::new(self.program, &self.stored_definitions).moved_by(closure);
        CapturedReads::of(closure)
            .iter()
            .any(|captured| moved.site(captured.place.root).is_some())
    }
}
