use super::kind_mismatch::KindMismatch;
use super::kind_sources::KindSources;
use super::kinds::ClosureKinds;
use crate::types::TypedProgram;

pub(super) struct KindMarking;

impl KindMarking {
    pub(super) fn mark(program: &mut TypedProgram) -> Vec<KindMismatch> {
        let mut modules = std::mem::take(&mut program.modules);
        let kinds = ClosureKinds::new(KindSources::of(program, &modules));
        let report = kinds.run(&mut modules);
        program.modules = modules;
        program.ownership.mutable_function_bindings = report.mutable_bindings;
        report.mismatches
    }
}
