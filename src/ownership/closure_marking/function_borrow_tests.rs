use super::sharing_fixture::SharingFixture;

struct FunctionBorrowFixture;

impl FunctionBorrowFixture {
    fn moves_in(bindings: &str, forms: &str) -> Vec<bool> {
        SharingFixture::moves(
            "(word str)",
            &format!("(let (name (str word) view (text-of name) {bindings}) {forms})"),
        )
    }
}

#[test]
fn a_borrow_returned_beside_the_closure_keeps_it_borrowing() {
    let moves = SharingFixture::moves(
        "(c (mut car))",
        "(->labeled :label (ref (:year c)) :value (delay (fn () (len (:make c)))))",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_later_call_of_a_closure_over_a_borrow_keeps_the_next_closure_borrowing() {
    let moves = FunctionBorrowFixture::moves_in(
        "part (fn () (len view)) size (delay (fn () (len name)))",
        "(println (part)) size",
    );
    assert_eq!(moves, [false, false]);
}

#[test]
fn a_later_call_through_two_closures_over_a_borrow_keeps_the_next_closure_borrowing() {
    let moves = FunctionBorrowFixture::moves_in(
        "part (fn () (len view)) whole (fn () (part)) size (delay (fn () (len name)))",
        "(println (whole)) size",
    );
    assert_eq!(moves, [false, false, false]);
}

#[test]
fn a_vector_of_opaque_values_read_later_keeps_the_closure_borrowing() {
    let moves = FunctionBorrowFixture::moves_in(
        "kept (vec (delay (fn () 1))) size (delay (fn () (len kept)))",
        "(println (len kept)) size",
    );
    assert_eq!(moves.last(), Some(&false));
}
