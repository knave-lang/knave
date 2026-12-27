mod closure_marks;
mod sharing_closures;

use rustc_hash::FxHashSet;

use super::returned_closures::ReturnedClosures;
use super::sunk_closures::SunkClosures;
use crate::core::BindingId;
use crate::types::TypedProgram;
use closure_marks::ClosureMarks;
use sharing_closures::SharingClosures;

pub(super) struct ClosureMarking<'d> {
    destroyed: &'d FxHashSet<BindingId>,
    is_complete: bool,
}

impl<'d> ClosureMarking<'d> {
    pub(super) fn sinking(program: &mut TypedProgram, destroyed: &'d FxHashSet<BindingId>) -> Self {
        let mut returned = ReturnedClosures::in_program(program);
        while let Some(sunk) = SunkClosures::among(&returned, program, destroyed) {
            sunk.sink(program);
            returned = ReturnedClosures::in_program(program);
        }
        let is_complete = returned.are_decided();
        if is_complete {
            ClosureMarks::of(&returned, program).write(program);
        }
        Self {
            destroyed,
            is_complete,
        }
    }

    pub(super) fn decide(self, program: &mut TypedProgram) {
        if self.is_complete {
            return;
        }
        let returned = ReturnedClosures::in_program(program);
        let functions = returned.functions_with_undecided_closures();
        let sharing = SharingClosures::within(&functions, program, self.destroyed);
        let moving = returned.without(|closure| sharing.include(closure));
        ClosureMarks::of(&moving, program).write(program);
    }
}
