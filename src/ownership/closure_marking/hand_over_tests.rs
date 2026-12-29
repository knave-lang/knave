use super::sharing_fixture::SharingFixture;

struct HandOverFixture;

impl HandOverFixture {
    fn over_a_mut_borrow(body: &str) -> Vec<bool> {
        SharingFixture::moves(
            "(q (labeled (mut (vec int)) int))",
            &format!("(let (size (fn () (len (:label q)))) {body})"),
        )
    }

    fn over_a_text(body: &str) -> Vec<bool> {
        SharingFixture::moves(
            "(word str)",
            &format!("(let (name (str word) size (fn () (len name))) {body})"),
        )
    }

    fn over_a_number(body: &str) -> Vec<bool> {
        SharingFixture::moves(
            "(number int)",
            &format!("(let (next (fn () (+ number 1))) {body})"),
        )
    }
}

#[test]
fn a_closure_handed_over_once_moves() {
    let moves = HandOverFixture::over_a_mut_borrow("(delay size)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_called_after_a_template_took_it_borrows() {
    let moves =
        HandOverFixture::over_a_mut_borrow("(let (kept (delay size)) (println (size)) kept)");
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_called_only_before_a_template_takes_it_moves() {
    let moves = HandOverFixture::over_a_mut_borrow("(println (size)) (delay size)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_called_after_a_template_that_only_calls_it_moves() {
    let moves =
        HandOverFixture::over_a_mut_borrow("(let (kept (run-once size)) (println (size)) kept)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_lent_by_a_written_borrow_moves() {
    let moves = HandOverFixture::over_a_mut_borrow("(println (called (ref size))) (delay size)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_called_after_an_alias_took_it_borrows() {
    let moves = HandOverFixture::over_a_mut_borrow(
        "(let (alias size kept (delay alias)) (println (size)) kept)",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_used_only_through_its_alias_moves() {
    let moves = HandOverFixture::over_a_mut_borrow("(let (alias size) (delay alias))");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_called_after_a_pair_took_it_borrows() {
    let moves = HandOverFixture::over_a_mut_borrow(
        "(let (sizes (pair size 1) kept (delay (first sizes))) (println (size)) kept)",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_that_each_pass_of_a_loop_hands_over_borrows() {
    let moves = HandOverFixture::over_a_mut_borrow(
        "(loop (i 0) (let (kept (delay size)) (if (< i 2) (recur (+ i 1)) kept)))",
    );
    assert!(!moves[0]);
}

#[test]
fn a_closure_that_another_closure_hands_over_borrows() {
    let moves =
        HandOverFixture::over_a_mut_borrow("(delay (fn () (+ (force (delay size)) (size))))");
    assert!(!moves[0]);
}

#[test]
fn a_closure_behind_a_captured_closure_that_is_handed_over_again_borrows() {
    let moves = HandOverFixture::over_a_mut_borrow(
        "(let (twice (fn () (* 2 (size))) kept (delay twice)) (println (twice)) kept)",
    );
    assert_eq!(moves, [false, false]);
}

#[test]
fn a_closure_that_owns_a_capture_moves_beside_a_reported_use() {
    let moves = HandOverFixture::over_a_text("(let (kept (delay size)) (println (size)) kept)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_that_owns_a_capture_borrows_beside_a_use_that_no_check_can_report() {
    let moves = HandOverFixture::over_a_text("(let (kept (matched size)) (println (size)) kept)");
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_that_owns_a_capture_borrows_through_an_unknown_text() {
    let moves = HandOverFixture::over_a_text("(matched size)");
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_in_a_local_that_a_template_copies_borrows() {
    let moves = HandOverFixture::over_a_text("(cloned size)");
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_that_a_template_copies_in_place_borrows() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(let (name (str word)) (cloned (fn () (len name))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_that_ends_a_form_which_a_template_copies_borrows() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(let (name (str word)) (cloned (do (println 1) (fn () (len name)))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_inside_a_copied_closure_borrows_when_it_is_used_again() {
    let moves = HandOverFixture::over_a_mut_borrow(
        "(cloned (fn () (let (kept (delay size)) (+ (size) (force kept)))))",
    );
    assert!(!moves[0]);
}

#[test]
fn a_closure_beside_a_copied_one_moves() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(let (name (str word) size (delay (fn () (len name)))) (println (force (cloned (fn () 1)))) size)",
    );
    assert_eq!(moves, [true, false]);
}

#[test]
fn a_closure_over_a_number_moves_however_often_it_is_handed_over() {
    let moves = HandOverFixture::over_a_number(
        "(let (kept (delay next) other (cloned next)) (println (next)) kept)",
    );
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_over_a_closure_over_a_number_moves_however_often_it_is_handed_over() {
    let moves = HandOverFixture::over_a_number(
        "(let (twice (fn () (* 2 (next))) kept (delay twice)) (println (twice)) kept)",
    );
    assert_eq!(moves, [true, true]);
}

#[test]
fn a_closure_written_inside_a_moving_closure_leaves_move_to_it() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(let (name (str word)) (inside (fn () (len name))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_in_a_local_that_a_moving_closure_takes_moves() {
    let moves = HandOverFixture::over_a_text("(inside size)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_cloned_closure_that_is_called_later_borrows() {
    let moves = HandOverFixture::over_a_text("(let (kept (cloned size)) (println (size)) kept)");
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_over_a_number_inside_a_moving_closure_is_written_as_move() {
    let moves = SharingFixture::moves("(number int)", "(inside (fn () (+ number 1)))");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_that_wraps_a_moving_one_inside_a_moving_closure_leaves_move_to_it() {
    let moves = HandOverFixture::over_a_text("(inside (fn () (size)))");
    assert_eq!(moves, [true, false]);
}

#[test]
fn a_closure_that_a_local_closure_only_calls_moves() {
    let moves = HandOverFixture::over_a_mut_borrow(
        "(let (run (fn ((work (fn () int))) (work))) (println (run size)) (delay size))",
    );
    assert!(moves[0]);
}

#[test]
fn a_closure_beside_another_one_that_is_used_again_moves() {
    let moves = SharingFixture::moves(
        "(q (labeled (mut (vec int)) int)) (r (labeled (mut (vec int)) int))",
        "(let (size (fn () (len (:label q))) other (fn () (len (:label r))) kept (delay other)) (println (other)) (println (force kept)) (delay size))",
    );
    assert!(moves[0]);
}

#[test]
fn a_closure_that_another_one_captures_after_it_was_taken_borrows() {
    let moves = HandOverFixture::over_a_mut_borrow(
        "(let (kept (delay size) again (fn () (size))) (println (again)) kept)",
    );
    assert!(!moves[0]);
}

#[test]
fn a_closure_over_an_opaque_value_that_is_used_again_borrows() {
    let moves = HandOverFixture::over_a_number(
        "(let (value (delay next) twice (fn () (* 2 (peek value))) kept (delay twice)) (println (twice)) kept)",
    );
    assert!(!moves[1]);
}

#[test]
fn a_closure_that_a_call_borrows_by_itself_moves() {
    let moves =
        HandOverFixture::over_a_mut_borrow("(println (bound-and-called size)) (delay size)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_that_a_text_puts_into_a_pattern_borrows_behind_a_pair() {
    let moves = HandOverFixture::over_a_text("(matched-pair (pair size 1))");
    assert_eq!(moves, [false]);
}

#[test]
fn a_closure_in_an_opaque_value_moves_through_an_unknown_text() {
    let moves = HandOverFixture::over_a_text("(let (kept (delay size)) (passed-on kept))");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_that_a_closure_hands_over_borrows() {
    for body in [
        "(run-once (fn () (let (again size) (again))))",
        "(run-once (fn () (called-by size)))",
        "(run-once (fn () ((first (pair size 1)))))",
        "(run-once (fn () (loop (i 0) (if (< i 2) (recur (+ i 1)) (called-by size)))))",
    ] {
        let moves = HandOverFixture::over_a_text(body);
        assert!(!moves[0], "{body}");
    }
}

#[test]
fn a_closure_that_a_closure_only_calls_or_lends_moves() {
    for body in [
        "(run-once (fn () (size)))",
        "(run-once (fn () (called (ref size))))",
        "(run-once (fn () (force (run-once size))))",
    ] {
        let moves = HandOverFixture::over_a_text(body);
        assert!(moves[0], "{body}");
    }
}

#[test]
fn a_closure_that_a_closure_makes_and_hands_over_moves() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(delay (fn () (let (name (str word) size (fn () (len name))) (delay size))))",
    );
    assert_eq!(moves, [true, true]);
}

#[test]
fn a_closure_made_in_a_closure_borrows_what_comes_from_outside() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(let (name (str word)) (run-once (fn () (run-once (fn () (len name))))))",
    );
    assert_eq!(moves, [true, false]);
}

#[test]
fn a_closure_over_a_number_made_in_a_closure_moves() {
    let moves = SharingFixture::moves(
        "(number int)",
        "(delay (fn () (delay (fn () (+ number 1)))))",
    );
    assert_eq!(moves, [true, true]);
}

#[test]
fn a_function_that_calls_its_parameter_once_leaves_a_handed_over_closure_a_move() {
    let moves = HandOverFixture::over_a_text("(use-once (fn () (delay size)))");
    assert!(moves[0]);
}

#[test]
fn a_function_that_may_call_its_parameter_again_keeps_a_handed_over_closure_borrowing() {
    let moves = HandOverFixture::over_a_text("(use-freely (fn () (delay size)))");
    assert!(!moves[0]);
}

#[test]
fn a_template_never_shows_by_its_type_that_it_calls_a_closure_once() {
    let moves = HandOverFixture::over_a_text("(run-once-kind (fn () (called-by size)))");
    assert!(!moves[0]);
}

#[test]
fn a_closure_handed_over_in_an_argument_that_runs_again_borrows() {
    for template in ["inside", "in-a-loop"] {
        for argument in [
            "(do (println 1) size)",
            "(let (again size) again)",
            "(if (> 1 0) size size)",
            "(first (pair size 1))",
            "(same size)",
            "(do (println 1) (first sizes))",
        ] {
            let moves = HandOverFixture::over_a_text(&format!(
                "(let (sizes (pair size 1)) ({template} {argument}))"
            ));
            assert_eq!(moves, [false], "{template} {argument}");
        }
    }
}

#[test]
fn a_closure_in_a_local_that_a_loop_of_a_text_calls_moves() {
    let moves = HandOverFixture::over_a_text("(in-a-loop size)");
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_made_anywhere_in_an_argument_that_runs_again_takes_nothing_from_outside() {
    for template in ["inside", "in-a-loop"] {
        for argument in [
            "(fn () (len name))",
            "(let (size (fn () (len name)) again size) again)",
            "(first (pair (fn () (len name)) 1))",
        ] {
            let moves = SharingFixture::moves(
                "(word str)",
                &format!("(let (name (str word)) ({template} {argument}))"),
            );
            assert_eq!(moves, [false], "{template} {argument}");
        }
    }
}

#[test]
fn a_closure_that_an_argument_makes_over_its_own_local_moves() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(inside (let (name (str word)) (fn () (len name))))",
    );
    assert_eq!(moves, [true]);
}

#[test]
fn a_closure_that_a_text_copies_inside_a_value_borrows() {
    for argument in [
        "(same size)",
        "(first (pair size 1))",
        "(same (fn () (size)))",
    ] {
        let moves = HandOverFixture::over_a_text(&format!("(cloned {argument})"));
        assert!(!moves[0], "{argument}");
    }
}

#[test]
fn a_closure_that_a_text_reads_only_a_number_of_moves() {
    let moves = HandOverFixture::over_a_text("(println (called-by (fn () 1))) (delay size)");
    assert!(moves[0]);
}
