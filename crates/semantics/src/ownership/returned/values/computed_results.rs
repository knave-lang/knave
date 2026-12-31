use super::computed_values::ComputedValues;
use super::emitted_value::EmittedValue;
use super::running_callees::RunningCallees;
use super::running_functions::RunningFunctions;
use crate::ownership::regions::UserRust;
use crate::types::{DefinitionTable, TypedExprKind, TypedProgram};

pub struct ComputedResults<'p> {
    values: ComputedValues<'p, RunningFunctions<'p>>,
    running: RunningFunctions<'p>,
    user_rust: UserRust<'p>,
}

impl<'p> ComputedResults<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        let running = RunningFunctions::new(program, definitions);
        Self {
            values: ComputedValues::new(program, running),
            running,
            user_rust: UserRust::of(program),
        }
    }

    pub fn include(&self, emitted: &EmittedValue<'p>) -> bool {
        match &emitted.value().kind {
            TypedExprKind::Control(_) => {
                emitted.choices().iter().any(|result| self.include(result))
            }
            TypedExprKind::Call(..) if emitted.is_a_reference() => false,
            TypedExprKind::Call(callee, _) if self.user_rust.implements(callee) => false,
            TypedExprKind::Call(callee, _) if self.running.include(callee) => true,
            _ => self.values.include(emitted.value()),
        }
    }
}
