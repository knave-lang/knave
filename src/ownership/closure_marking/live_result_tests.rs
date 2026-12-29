use super::sharing_fixture::SharingFixture;

struct LiveResultFixture;

impl LiveResultFixture {
    const PART: &str = "(c (mut car))";

    fn takes_name_after(body: &str) -> bool {
        let moves = SharingFixture::moves("(word str)", &format!("(let (name (str word)) {body})"));
        moves.last() == Some(&true)
    }

    fn takes_the_car_in(body: &str) -> bool {
        SharingFixture::moves(Self::PART, body).last() == Some(&true)
    }
}

#[test]
fn a_part_that_a_pattern_binds_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(match c ((car :make make) (do (println make) (delay (fn () (:year c))))))"
    ));
}

#[test]
fn a_result_read_through_a_bound_part_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(pair (match c ((car :make make) (text-of make))) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_part_stored_in_an_earlier_local_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(let (views (vec \"a\")) (match c ((car :make make) (push! views (text-of make)))) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_part_stored_through_a_shared_borrow_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(let (views (new-cell (vec \"a\"))) (match c ((car :make make) (stash views (text-of make)))) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_part_passed_to_a_shared_vector_leaves_the_closure_a_move() {
    assert!(LiveResultFixture::takes_the_car_in(
        "(let (views (vec \"a\")) (match c ((car :make make) (println (both-sizes views (text-of make))))) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_part_that_a_loop_passes_on_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(loop (seen \"a\" index 0) (if (< index 1) (match c ((car :make make) (recur (text-of make) (+ index 1)))) (delay (fn () (:year c)))))"
    ));
}

#[test]
fn a_part_in_the_first_value_of_a_loop_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(loop (seen (match c ((car :make make) (text-of make))) index 0) (if (< index 1) (recur \"a\" (+ index 1)) (delay (fn () (:year c)))))"
    ));
}

#[test]
fn a_name_for_a_result_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_name_after(
        "(let (view (text-of name) other view) (delay (fn () (len name))))"
    ));
}

#[test]
fn a_plain_result_leaves_the_closure_a_move() {
    assert!(LiveResultFixture::takes_name_after(
        "(let (size (len (text-of name))) (println size) (delay (fn () (len name))))"
    ));
}

#[test]
fn a_result_of_plain_data_beside_another_view_leaves_the_closure_a_move() {
    assert!(LiveResultFixture::takes_name_after(
        "(let (sized (pair (length-of name) word)) (println (first sized)) (delay (fn () (len name))))"
    ));
}

#[test]
fn a_result_out_of_scope_leaves_the_closure_a_move() {
    assert!(LiveResultFixture::takes_name_after(
        "(do (let (view (text-of name)) (println view)) (delay (fn () (len name))))"
    ));
}

#[test]
fn a_result_in_another_arm_leaves_the_closure_a_move() {
    assert!(LiveResultFixture::takes_name_after(
        "(match (some 1) ((some _) (let (view (text-of name)) (println view) (delay (fn () 0)))) (none (delay (fn () (len name)))))"
    ));
}

#[test]
fn a_result_in_the_other_branch_leaves_the_closure_a_move() {
    assert!(LiveResultFixture::takes_name_after(
        "(if (> 2 1) (pair (text-of name) (delay (fn () 0))) (pair \"a\" (delay (fn () (len name)))))"
    ));
}

#[test]
fn a_result_made_after_the_closure_leaves_it_a_move() {
    assert!(LiveResultFixture::takes_name_after(
        "(let (size (delay (fn () (len name))) other word) (println other) size)"
    ));
}

#[test]
fn a_local_that_a_loop_passes_on_does_not_keep_its_own_closure_borrowing() {
    assert!(LiveResultFixture::takes_name_after(
        "(loop (seen (vec word) index 0) (if (< index 1) (recur seen (+ index 1)) (delay (fn () (len seen)))))"
    ));
}

#[test]
fn a_copy_field_beside_the_closure_leaves_it_a_move() {
    assert!(LiveResultFixture::takes_the_car_in(
        "(pair (:year c) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_local_that_holds_a_copy_field_leaves_the_closure_a_move() {
    assert!(LiveResultFixture::takes_the_car_in(
        "(let (year (:year c)) (println year) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_part_that_a_function_stores_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(let (views (vec \"a\")) (match c ((car :make make) (add-view! views (text-of make)))) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_part_stored_through_a_mut_parameter_keeps_the_closure_borrowing() {
    let moves = SharingFixture::moves(
        "(views (mut (vec (ref str)))) (c (mut car))",
        "(match c ((car :make make) (push! views (text-of make)))) (delay (fn () (:year c)))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_part_stored_in_a_matched_name_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(match (vec \"a\") (views (do (match c ((car :make make) (push! views (text-of make)))) (delay (fn () (:year c))))))"
    ));
}

#[test]
fn a_part_in_a_matched_temporary_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(match (some (->tag :view (match c ((car :make make) (text-of make))))) ((some _) (delay (fn () (:year c)))) (none (delay (fn () (:year c)))))"
    ));
}

#[test]
fn a_part_stored_inside_an_earlier_value_keeps_the_closure_borrowing() {
    assert!(!LiveResultFixture::takes_the_car_in(
        "(pair (let (views (vec \"a\")) (match c ((car :make make) (push! views (text-of make)))) views) (delay (fn () (:year c))))"
    ));
}

#[test]
fn a_result_keeps_a_closure_in_the_first_branch_borrowing() {
    let moves = SharingFixture::moves(
        "(word str)",
        "(let (name (str word) view (text-of name)) (if (> 2 1) (delay (fn () (len name))) (delay (fn () 0))))",
    );
    assert_eq!(moves.first(), Some(&false));
}
