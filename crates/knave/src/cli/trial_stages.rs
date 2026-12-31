use crate::check::ProgramChecker;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::emit::RustEmitter;
use crate::expand::Program;
use crate::ownership::EnforcedOwnership;
use crate::source::Span;
use crate::types::{BodyFailures, TypedProgram};

pub struct TrialStages;

impl TrialStages {
    pub fn check(program: &Program) -> Result<TypedProgram, Diagnostics> {
        ProgramChecker::check::<EnforcedOwnership>(program)
    }

    pub fn failing_alone(program: &Program, functions: &[BindingId]) -> Vec<BindingId> {
        BodyFailures::of(program).among(functions)
    }

    pub fn emit(typed: &TypedProgram, entry: Span) -> Option<String> {
        RustEmitter::emit(typed, entry)
            .ok()
            .map(|emitted| emitted.code)
    }
}
