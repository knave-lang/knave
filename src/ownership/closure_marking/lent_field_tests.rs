use super::sharing_fixture::SharingFixture;

struct LentFieldFixture;

impl LentFieldFixture {
    const PLOT: &str = "(p (mut plot))";

    fn moves_in(body: &str) -> Vec<bool> {
        SharingFixture::moves(Self::PLOT, body)
    }
}

#[test]
fn a_template_over_a_field_of_a_mut_parameter_keeps_the_closure_borrowing() {
    let moves = LentFieldFixture::moves_in("(pair (read (:count p)) (delay (fn () (:year p))))");
    assert_eq!(moves, [false]);
}

#[test]
fn a_template_over_a_field_of_a_ref_parameter_leaves_the_closure_a_move() {
    let moves = SharingFixture::moves(
        "(p (ref plot))",
        "(pair (read (:count p)) (delay (fn () (:year p))))",
    );
    assert_eq!(moves, [true]);
}

#[test]
fn a_function_over_a_field_of_a_mut_parameter_leaves_the_closure_a_move() {
    let moves =
        LentFieldFixture::moves_in("(pair (read-cell (:count p)) (delay (fn () (:year p))))");
    assert_eq!(moves, [true]);
}

#[test]
fn a_template_over_a_mut_behind_a_mut_keeps_the_closure_borrowing() {
    let moves = SharingFixture::moves(
        "(p (mut (pair (mut (cell int)) int)))",
        "(match p ((pair number _) (pair (read number) (delay (fn () (read number))))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_template_over_a_stored_borrow_behind_a_mut_parameter_leaves_the_closure_a_move() {
    let moves = SharingFixture::moves(
        "(f (mut flag))",
        "(pair (len (:view f)) (delay (fn () (:year f))))",
    );
    assert_eq!(moves, [true]);
}

#[test]
fn a_destructor_value_that_changes_a_copy_keeps_the_closure_borrowing() {
    let moves = SharingFixture::moves(
        "(start int)",
        "(let (count start counter (->counter :count (mut count))) (delay (fn () count)))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_mut_borrow_of_a_copy_used_later_keeps_the_closure_borrowing() {
    let moves = SharingFixture::moves(
        "(start int)",
        "(let (count start lent (mut count) kept (delay (fn () count))) (println lent) kept)",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_mut_borrow_of_a_copy_made_after_the_closure_leaves_it_a_move() {
    let moves = SharingFixture::moves(
        "(start int)",
        "(let (count start kept (delay (fn () count)) lent (mut count)) (println lent) kept)",
    );
    assert_eq!(moves, [true]);
}

#[test]
fn a_late_drop_of_a_borrow_made_after_the_closure_leaves_it_a_move() {
    let moves = SharingFixture::moves(
        "(start int)",
        "(let (count start kept (delay (fn () count)) counter (->counter :count (mut count))) kept)",
    );
    assert_eq!(moves, [true]);
}
