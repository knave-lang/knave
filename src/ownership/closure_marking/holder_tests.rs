use super::sharing_fixture::SharingFixture;

struct HolderFixture;

impl HolderFixture {
    fn takes_name_after(holder: &str, forms: &str) -> bool {
        let moves = SharingFixture::moves(
            "(word str)",
            &format!("(let (name (str word) kept {holder}) {forms} (delay (fn () (len name))))"),
        );
        moves == [true]
    }
}

const NOTED: &str = "(->noted :view (text-of name) :note (str word))";

#[test]
fn a_holder_that_a_function_takes_holds_nothing() {
    assert!(HolderFixture::takes_name_after(NOTED, "(dispose kept)"));
}

#[test]
fn a_holder_that_a_let_takes_holds_nothing() {
    assert!(HolderFixture::takes_name_after(
        NOTED,
        "(let (other kept) (dispose other))"
    ));
}

#[test]
fn a_holder_that_a_template_takes_may_still_hold_its_value() {
    assert!(!HolderFixture::takes_name_after(NOTED, "(gone kept)"));
}

#[test]
fn a_holder_set_again_after_a_move_holds_its_value() {
    assert!(!HolderFixture::takes_name_after(
        NOTED,
        &format!("(dispose kept) (set! kept {NOTED})")
    ));
}

#[test]
fn a_holder_set_again_in_one_branch_may_hold_its_value() {
    assert!(!HolderFixture::takes_name_after(
        NOTED,
        &format!("(dispose kept) (if (> 2 1) (set! kept {NOTED}) (do))")
    ));
}

#[test]
fn a_holder_set_again_and_moved_again_holds_nothing() {
    assert!(HolderFixture::takes_name_after(
        NOTED,
        &format!("(dispose kept) (set! kept {NOTED}) (dispose kept)")
    ));
}

#[test]
fn a_holder_moved_in_one_branch_may_hold_its_value() {
    assert!(!HolderFixture::takes_name_after(
        NOTED,
        "(if (> 2 1) (dispose kept) (do))"
    ));
}

#[test]
fn a_holder_whose_pattern_leaves_a_part_holds_that_part() {
    assert!(!HolderFixture::takes_name_after(
        &format!("(noted-parts/both {NOTED} {NOTED})"),
        "(let-match ((noted-parts/both first-part _) kept) (dispose first-part))"
    ));
}

#[test]
fn a_holder_whose_field_moves_holds_its_other_fields() {
    assert!(!HolderFixture::takes_name_after(
        &format!("(->noted-numbers :tag {NOTED} :numbers (vec 1 2))"),
        "(println (len (assoc (:numbers kept) 0 9)))"
    ));
}
