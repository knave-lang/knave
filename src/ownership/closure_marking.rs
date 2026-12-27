mod closure_marks;
mod sharing_closures;
#[cfg(test)]
mod sharing_fixture;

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
        let moving = returned.without(program, |closure| sharing.include(closure));
        ClosureMarks::of(&moving, program).write(program);
    }
}

#[cfg(test)]
mod tests {
    use super::sharing_fixture::SharingFixture;

    #[test]
    fn a_captured_closure_that_changes_a_local_and_runs_later_keeps_both_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0 next (fn () (set! count (+ count 1)) count) last (count-up (fn () (next)))) (println (next)) last)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_later_read_of_what_a_captured_closure_changes_keeps_both_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0 next (fn () (set! count (+ count 1)) count) last (count-up (fn () (next)))) (println count) last)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_changing_closure_behind_another_closure_keeps_each_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0 next (fn () (set! count (+ count 1)) count) between (fn () (next)) last (count-up (fn () (between)))) (println (next)) last)"
            ),
            [false, false, false]
        );
    }

    #[test]
    fn a_captured_closure_that_changes_a_local_and_runs_no_more_moves() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 0 next (fn () (set! count (+ count 1)) count)) (count-up (fn () (next))))"
            ),
            [true, true]
        );
    }

    #[test]
    fn a_captured_closure_that_only_reads_moves_beside_a_later_call() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (fn () (len name)) kept (delay (fn () (size)))) (println (size)) kept)"
            ),
            [true, true]
        );
    }

    #[test]
    fn a_captured_closure_that_changes_only_its_own_local_moves_beside_a_later_call() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (fn () (let (total 0) (set! total (len name)) total)) kept (delay (fn () (size)))) (println (size)) kept)"
            ),
            [true, true]
        );
    }

    #[test]
    fn a_captured_opaque_value_used_later_keeps_both_closures_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name))) kept (delay (fn () (peek size)))) (println (peek size)) kept)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_captured_opaque_value_beside_its_own_capture_keeps_both_closures_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name)))) (delay (fn () (+ (len name) (peek size)))))"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_later_view_of_what_a_captured_opaque_value_borrows_keeps_both_closures_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name))) view (as-str name) kept (delay (fn () (peek size)))) (println view) kept)"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_captured_opaque_value_that_nothing_else_uses_moves() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name)))) (delay (fn () (peek size))))"
            ),
            [true, true]
        );
    }

    #[test]
    fn a_later_read_of_a_copy_that_a_captured_opaque_value_holds_leaves_each_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (count 5 next (delay (fn () (+ count 1))) kept (delay (fn () (peek next)))) (println count) kept)"
            ),
            [true, true]
        );
    }

    #[test]
    fn the_first_of_three_opaque_values_used_later_keeps_each_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name))) twice (delay (fn () (* 2 (peek size)))) kept (delay (fn () (peek twice)))) (println (peek size)) kept)"
            ),
            [false, false, false]
        );
    }

    #[test]
    fn an_opaque_value_behind_a_captured_closure_used_later_keeps_each_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name))) again (fn () (peek size)) kept (delay (fn () (again)))) (println (peek size)) kept)"
            ),
            [false, false, false]
        );
    }

    #[test]
    fn an_opaque_value_that_the_function_also_returns_still_moves_its_capture() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name))) kept (delay (fn () (peek size)))) (pair size kept))"
            ),
            [true, false]
        );
    }

    #[test]
    fn an_opaque_value_that_a_call_made_used_later_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (measuring name) kept (delay (fn () (peek size)))) (println (peek size)) kept)"
            ),
            [false]
        );
    }

    #[test]
    fn a_later_read_of_what_the_first_of_three_opaque_values_takes_keeps_each_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name))) twice (delay (fn () (* 2 (peek size)))) kept (delay (fn () (peek twice)))) (println name) kept)"
            ),
            [false, false, false]
        );
    }
}
