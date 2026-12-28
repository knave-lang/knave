mod closure_marks;
#[cfg(test)]
mod function_borrow_tests;
#[cfg(test)]
mod holder_tests;
mod sharing_closures;
#[cfg(test)]
mod sharing_fixture;
#[cfg(test)]
mod statement_tests;
#[cfg(test)]
mod temporary_tests;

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

    #[test]
    fn a_borrow_set_into_an_earlier_local_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view word) (set! view (as-str name)) (let (size (delay (fn () (len name)))) (println view) size))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_pushed_into_an_earlier_local_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) views (vec word)) (push! views (as-str name)) (let (size (delay (fn () (len name)))) (println (len views)) size))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_stored_through_a_borrow_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) views (vec word) lent (mut views)) (push! lent (as-str name)) (let (size (delay (fn () (len name)))) (println (len views)) size))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_stored_by_a_closure_keeps_the_next_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) view word store! (fn () (set! view (as-str name)))) (store!) (let (size (delay (fn () (len name)))) (println view) size))"
            ),
            [false, false]
        );
    }

    #[test]
    fn a_borrow_stored_through_a_shared_borrow_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word (ref str))",
                "(let (name (str word) views (new-cell (vec word))) (stash views (as-str name)) (delay (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_shared_borrow_of_a_vector_stores_nothing_in_it() {
        assert_eq!(
            SharingFixture::moves(
                "(word (ref str))",
                "(let (name (str word) views (vec word)) (println (both-sizes views (as-str name))) (let (size (delay (fn () (len name)))) (println (len views)) size))"
            ),
            [true]
        );
    }

    #[test]
    fn a_changed_value_that_holds_no_borrow_stores_none() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) sizes (vec 1)) (add-size! sizes (as-str name)) (let (size (delay (fn () (len name)))) (println (len sizes)) size))"
            ),
            [true]
        );
    }

    #[test]
    fn a_changed_value_does_not_store_its_own_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word (ref str))",
                "(let (tags (vec (->tag :view word))) (push! tags (->tag :view word)) (delay (fn () (len tags))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_value_passed_as_a_borrow_beside_the_closure_keeps_it_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (beside (as-str name) (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_passed_after_a_nested_call_keeps_its_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (around (delay (fn () (len name))) (as-str name)))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_passed_to_an_earlier_call_leaves_the_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (println (as-str name)) (delay (fn () (len name))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_temporary_with_a_destructor_keeps_its_borrow_until_its_form_ends() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (beside-any (size-of-tag (->tag :view (as-str name))) (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_temporary_without_a_destructor_keeps_no_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (beside-any (size-of-glimpse (->glimpse :view (text-of name))) (fn () (len name))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_temporary_of_an_earlier_form_keeps_no_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (println (size-of-tag (->tag :view (as-str name)))) (delay (fn () (len name))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_temporary_of_an_earlier_let_keeps_no_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) early (size-of-tag (->tag :view (as-str name)))) (println early) (delay (fn () (len name))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_temporary_that_a_let_borrows_keeps_its_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (ref (->tag :view (as-str name)))) (println (:view kept)) (delay (fn () (len name))))"
            ),
            [false]
        );
    }

    #[test]
    fn a_matched_temporary_keeps_the_borrow_of_a_part_that_no_name_takes() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (match (some (->tag :view (as-str name))) ((some _) (delay (fn () (len name)))) (none (delay (fn () 0)))))"
            ),
            [false, true]
        );
    }

    #[test]
    fn an_opaque_value_that_a_closure_reads_stores_no_borrow() {
        assert_eq!(
            SharingFixture::moves(
                "",
                "(let (number 5 early (count-up (fn () (+ number 1))) kept (delay (fn () (+ number (peek early)))) later (delay (fn () (+ number (peek kept))))) (println (peek kept)) kept)"
            ),
            [true, true, false]
        );
    }

    #[test]
    fn a_part_with_a_destructor_keeps_the_borrow_of_a_local_that_no_later_form_reads() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (some (->tag :view (as-str name)))) (let (size (delay (fn () (len name)))) (println name) size))"
            ),
            [false]
        );
    }

    #[test]
    fn a_borrow_stored_from_one_local_into_another_keeps_the_closure_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word (ref str))",
                "(let (name (str word) views (vec word) others (vec word)) (push! views (as-str name)) (push! others (at views 0)) (let (size (delay (fn () (len name)))) (println (len others)) size))"
            ),
            [false]
        );
    }

    #[test]
    fn a_temporary_made_after_the_closure_leaves_the_closure_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) size (delay (fn () (len name)))) (println (size-of-tag (->tag :view (as-str name)))) size)"
            ),
            [true]
        );
    }

    #[test]
    fn a_borrowed_local_that_moves_before_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (->noted :view (text-of name) :note (str word)) seen (ref kept)) (println (:note seen)) (dispose kept) (delay (fn () (len name))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_matched_local_that_moves_before_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word) kept (some (->noted :view (text-of name) :note (str word)))) (match kept ((some _) (do (dispose kept) (delay (fn () (len name))))) (none (delay (fn () 0)))))"
            ),
            [true, true]
        );
    }

    #[test]
    fn a_matched_name_that_moves_before_the_closure_leaves_it_a_move() {
        assert_eq!(
            SharingFixture::moves(
                "(word str)",
                "(let (name (str word)) (match (some (->noted :view (text-of name) :note (str word))) (kept (do (dispose kept) (delay (fn () (len name)))))))"
            ),
            [true]
        );
    }

    #[test]
    fn a_borrow_passed_to_a_closure_that_stores_it_keeps_the_next_one_borrowing() {
        assert_eq!(
            SharingFixture::moves(
                "(word (ref str))",
                "(let (name (str word) views (vec word) add! (fn ((view (ref str))) (push! views view))) (add! (as-str name)) (let (size (delay (fn () (len name)))) (println (len views)) size))"
            ),
            [false, false]
        );
    }
}
