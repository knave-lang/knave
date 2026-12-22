use super::function_pointers::FunctionPointers;
use super::plan::EmitPlan;
use super::planned_program::PlannedProgram;
use super::pointer_candidates::PointerCandidates;
use super::refused_pointers::RefusedPointers;
use crate::types::TypedProgram;

pub(super) struct SettledPointers<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
}

impl<'a> SettledPointers<'a> {
    pub(super) fn of(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> FunctionPointers {
        Self { program, plan }.settled(PointerCandidates::of(program, plan))
    }

    fn settled(&self, pointers: FunctionPointers) -> FunctionPointers {
        let planned = PlannedProgram::new(self.program, self.plan, &pointers);
        let refused = RefusedPointers::of(planned);
        if refused.is_empty() {
            pointers
        } else {
            self.settled(pointers.without(&refused))
        }
    }
}
