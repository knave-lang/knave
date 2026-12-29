use super::sharing_fixture::SharingFixture;

struct TemporaryFixture;

impl TemporaryFixture {
    fn moves_in(body: &str) -> Vec<bool> {
        SharingFixture::moves("(word str)", &format!("(let (name (str word)) {body})"))
    }
}

#[test]
fn a_borrow_in_a_temporary_argument_keeps_the_closure_borrowing() {
    let moves = TemporaryFixture::moves_in(
        "(pair (size-of-tag (->tag :view (text-of name))) (delay (fn () (len name))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_borrow_in_a_temporary_argument_outlasts_a_later_inner_statement() {
    let moves = TemporaryFixture::moves_in(
        "(pair (size-of-tag (->tag :view (text-of name))) (do (println 1) (delay (fn () (len name)))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_borrow_in_a_written_borrow_of_a_temporary_keeps_the_closure_borrowing() {
    let moves = TemporaryFixture::moves_in(
        "(let (tag (ref (->tag :view (text-of name)))) (println (:view tag)) (delay (fn () (len name))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_borrow_in_a_matched_temporary_keeps_the_closure_borrowing() {
    let moves = TemporaryFixture::moves_in(
        "(match (some (->tag :view (text-of name))) ((some _) (delay (fn () (len name)))) (none (delay (fn () 0))))",
    );
    assert_eq!(moves.first(), Some(&false));
}

#[test]
fn a_borrow_of_another_local_in_a_temporary_leaves_the_closure_a_move() {
    let moves = TemporaryFixture::moves_in(
        "(let (other (str \"b\")) (println (length-of name)) (pair (size-of-tag (->tag :view (text-of other))) (delay (fn () (len name)))))",
    );
    assert_eq!(moves, [true]);
}
