use rustc_hash::FxHashSet;

use super::closure_marks::ClosureMarks;
use super::returned_closures::ReturnedClosures;
use super::sunk_closures::SunkClosures;
use crate::core::BindingId;
use crate::types::TypedProgram;

pub(super) struct ClosureMarking<'d> {
    destroyed: &'d FxHashSet<BindingId>,
}

impl<'d> ClosureMarking<'d> {
    pub(super) fn new(destroyed: &'d FxHashSet<BindingId>) -> Self {
        Self { destroyed }
    }

    pub(super) fn after_sinking(&self, program: &mut TypedProgram) {
        let mut returned = ReturnedClosures::in_program(program);
        while let Some(sunk) = SunkClosures::among(&returned, program, self.destroyed) {
            sunk.sink(program);
            returned = ReturnedClosures::in_program(program);
        }
        ClosureMarks::of(&returned, program).write(program);
    }
}
