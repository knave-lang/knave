use super::sharing_fixture::SharingFixture;

struct StatementFixture;

impl StatementFixture {
    fn takes_number_in(body: &str) -> bool {
        let moves = SharingFixture::moves("", &format!("(let (number (new-cell 5)) {body})"));
        moves.last() == Some(&true)
    }
}

#[test]
fn a_template_earlier_in_the_statement_keeps_the_closure_borrowing() {
    assert!(!StatementFixture::takes_number_in(
        "(pair (read number) (delay (fn () (read number))))"
    ));
}

#[test]
fn a_function_earlier_in_the_statement_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(pair (read-cell number) (delay (fn () (read number))))"
    ));
}

#[test]
fn a_template_in_the_value_of_a_match_keeps_the_closure_borrowing() {
    assert!(!StatementFixture::takes_number_in(
        "(match (read number) (seen (do (println seen) (delay (fn () (read number))))))"
    ));
}

#[test]
fn a_template_at_the_end_of_a_block_keeps_the_closure_borrowing() {
    assert!(!StatementFixture::takes_number_in(
        "(pair (do (println 1) (read number)) (delay (fn () (read number))))"
    ));
}

#[test]
fn a_template_in_an_earlier_statement_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(println (read number)) (delay (fn () (read number)))"
    ));
}

#[test]
fn a_template_in_an_earlier_let_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(let (seen (read number)) (println seen) (delay (fn () (read number))))"
    ));
}

#[test]
fn a_template_whose_borrowed_result_a_let_holds_keeps_the_closure_borrowing() {
    assert!(!StatementFixture::takes_number_in(
        "(let (seen (lend number)) (println seen) (delay (fn () (read number))))"
    ));
}

#[test]
fn a_template_inside_the_value_of_a_let_that_holds_a_borrow_keeps_the_closure_borrowing() {
    assert!(!StatementFixture::takes_number_in(
        "(let (seen (lend (new-cell (read number)))) (println seen) (delay (fn () (read number))))"
    ));
}

#[test]
fn a_template_in_a_condition_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(loop (index 0) (if (< index (read number)) (recur (+ index 1)) (delay (fn () (read number)))))"
    ));
}

#[test]
fn a_template_in_the_first_value_of_a_loop_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(loop (index (read number)) (if (> index 0) (recur (- index 1)) (delay (fn () (read number)))))"
    ));
}

#[test]
fn a_template_beside_a_borrow_in_the_first_values_of_a_loop_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(loop (index (read number) text \"a\") (if (> index 0) (recur (- index 1) text) (delay (fn () (read number)))))"
    ));
}

#[test]
fn a_borrow_in_an_earlier_first_value_of_a_loop_keeps_the_closure_borrowing() {
    assert!(!StatementFixture::takes_number_in(
        "(loop (seen (lend number) index (read number)) (if (> index (deref seen)) (recur seen (- index 1)) (delay (fn () (read number)))))"
    ));
}

#[test]
fn a_template_in_another_branch_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(if (> 2 1) (pair (read number) (delay (fn () 0))) (pair 1 (delay (fn () (read number)))))"
    ));
}

#[test]
fn a_template_of_an_earlier_turn_of_a_loop_leaves_the_closure_a_move() {
    assert!(StatementFixture::takes_number_in(
        "(loop (index 0) (if (> index 2) (delay (fn () (read number))) (do (println index) (println (read number)) (recur (+ index 1)))))"
    ));
}
