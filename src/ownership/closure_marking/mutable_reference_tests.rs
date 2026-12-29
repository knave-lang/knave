use super::sharing_fixture::SharingFixture;

struct LabeledFixture;

impl LabeledFixture {
    fn moves_in(body: &str) -> Vec<bool> {
        SharingFixture::moves("(q (labeled (mut (vec int)) int))", body)
    }
}

#[test]
fn a_mut_borrow_in_a_field_that_nothing_reads_later_moves() {
    let moves = LabeledFixture::moves_in("(delay (fn () (len (:label q))))");
    assert_eq!(moves, [true]);
}

#[test]
fn a_mut_borrow_in_a_field_read_later_keeps_the_closure_borrowing() {
    let moves = LabeledFixture::moves_in(
        "(let (size (delay (fn () (len (:label q))))) (println (len (:label q))) size)",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_local_that_takes_a_mut_borrow_out_of_a_field_keeps_the_closure_borrowing() {
    let moves = LabeledFixture::moves_in(
        "(let (label (:label q) size (delay (fn () (len label)))) (println (len label)) size)",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_local_that_takes_a_mut_borrow_and_is_read_no_more_moves() {
    let moves = LabeledFixture::moves_in("(let (label (:label q)) (delay (fn () (len label))))");
    assert_eq!(moves, [true]);
}

#[test]
fn a_copy_behind_a_mut_borrow_in_a_field_keeps_the_closure_borrowing() {
    let moves = SharingFixture::moves(
        "(q (labeled (mut car) int))",
        "(let (year (delay (fn () (:year (:label q))))) (println (:year (:label q))) year)",
    );
    assert_eq!(moves, [false]);
}

#[test]
fn a_copy_field_beside_a_mut_borrow_moves() {
    let moves = LabeledFixture::moves_in(
        "(let (value (delay (fn () (:value q)))) (println (len (:label q))) value)",
    );
    assert_eq!(moves, [true]);
}

#[test]
fn an_owned_field_read_later_moves() {
    let moves = SharingFixture::moves(
        "(q (labeled (vec int) int))",
        "(let (size (delay (fn () (len (:label q))))) (println (len (:label q))) size)",
    );
    assert_eq!(moves, [true]);
}

#[test]
fn a_local_that_holds_a_mut_borrow_beside_an_earlier_closure_keeps_the_next_one_borrowing() {
    let moves = LabeledFixture::moves_in(
        "(let (label (:label q) size (fn () (len label)) kept (delay (fn () (len label)))) (println (size)) kept)",
    );
    assert_eq!(moves, [false, false]);
}
