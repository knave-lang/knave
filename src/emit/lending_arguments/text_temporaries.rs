use super::borrowing_types::BorrowingTypes;
use super::nameless_values::NamelessValues;
use crate::core::LeftTemporaries;
use crate::types::{ClauseChoice, PassedCall, Type, TypedExpr, TypedExprKind, TypedProgram};

pub(super) struct TextTemporaries<'p> {
    program: &'p TypedProgram,
    borrowing: BorrowingTypes<'p>,
    nameless: NamelessValues<'p>,
}

impl<'p> TextTemporaries<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            borrowing: BorrowingTypes::new(program),
            nameless: NamelessValues::new(program),
        }
    }

    pub(super) fn may_be_borrowed_by(&self, value: &TypedExpr) -> bool {
        self.borrowing.may_include_or_leave_open(&value.ty) && self.may_lend_inside(value)
    }

    pub(super) fn may_follow(&self, template: &TypedExpr) -> bool {
        self.may_be_left_by(template, &LeftTemporaries::with_a_drop())
    }

    fn may_lend_inside(&self, value: &TypedExpr) -> bool {
        self.may_lend_itself(value)
            || (value.children().into_iter()).any(|part| self.may_lend_inside(part))
    }

    fn may_lend_itself(&self, value: &TypedExpr) -> bool {
        match (&value.kind, PassedCall::of(value)) {
            (_, Some(call)) => self.may_be_borrowed_by_the_result(call),
            (TypedExprKind::Leaf(_), None) => self.may_be_borrowed_by_a_leaf(value),
            (TypedExprKind::Control(_), None) => false,
            _ => (value.children().into_iter()).any(|part| self.nameless.are_borrowed_by(part)),
        }
    }

    fn may_be_borrowed_by_the_result(&self, call: PassedCall) -> bool {
        (call.callee.ty.parts().last())
            .is_some_and(|result| self.borrowing.may_include_or_leave_open(result))
            && (self.nameless.are_lent_to(call)
                || self.may_be_left_by(
                    call.callee,
                    &LeftTemporaries::that_lend_beside(self.nameless.passed_to(call)),
                ))
    }

    fn may_be_borrowed_by_a_leaf(&self, leaf: &TypedExpr) -> bool {
        !matches!(leaf.ty, Type::Function(..))
            && self.borrowing.may_include_or_leave_open(&leaf.ty)
            && self.may_be_left_by(leaf, &LeftTemporaries::that_lend_beside(Vec::new()))
    }

    fn may_be_left_by(&self, template: &TypedExpr, left: &LeftTemporaries) -> bool {
        ClauseChoice::new(self.program)
            .read_selected_template(template, false, |parsed| left.may_follow(parsed))
    }
}

#[cfg(test)]
mod tests {
    use super::TextTemporaries;
    use crate::types::TypedProgramFixture;

    struct TextFixture;

    impl TextFixture {
        const DECLARATIONS: &str = "
            (defstruct coin :x int)
            (derive coin clone copy)
            (defstruct point :w int :name string :coin coin)
            (defstruct plot :w int :name string :coin coin :id int)
            (type name (fn () string))
            (defn name () (str \"abc\"))
            (type same (fn ((ref string)) (ref string)))
            (defn same (s) s)
            (def text-of (rust \"{0}.as_str()\" (fn (string) (ref str))))
            (def view-of (rust \"std::convert::AsRef::<str>::as_ref(&{0})\" (fn ((ref string)) (ref str))))
            (def size-of-text (rust \"{0}.len() as i64\" (fn (string) int)))
            (def shouted (rust \"{0}.to_uppercase()\" (fn (string) string)))
            (def passed (rust \"std::convert::identity({0})\" (fn ((ref str)) (ref str))))
            (def number-of (rust \"&{0}\" (fn (int) (ref int))))
            (def slot-of (rust \"std::convert::identity(&mut {0})\" (fn (int) (mut int))))
            (def title (rust \"String::from(\\\"t\\\")\" string))
            (def five (rust \"&mut 5\" (fn () (mut int))))
            (def shared-five (rust \"&5\" (fn () (ref int))))
            (def five-slot (rust \"&mut 5\" (mut int)))
            (def view-of-lent (rust \"std::ops::Deref::deref(&{0})\" (fn ((ref int)) (ref int))))
            (def number (rust \"{&0}.same()\" (fn ((ref int)) (ref int))))
            (type same-number (fn ((ref int)) (ref int)))
            (defn same-number (n) n)
            (type unwrapped (fn ((option (ref int))) (ref int)))
            (defn unwrapped (n) (unwrap n))
            (type changed! (fn ((mut int)) (mut int)))
            (defn changed! (n) (set! n 7) n)
            (def copied (rust \"{0}.clone()\" (where ((a clone)) (fn (a) a))))
            (type text-length (fn ((ref str)) int))
            (defn text-length (text) (len text))";

        fn may_be_borrowed_by(argument: &str) -> bool {
            let fixture = TypedProgramFixture::new(&format!(
                "{} (type probe (where ((a clone) (t (has :w int) (has :name string) (has :coin coin))) (fn (string (ref string) (fn () a) (ref t)) int)))
                 (defn probe (owned lent made p) (local named (->point :w 1 :name (str \"n\") :coin (->coin :x 2))) (local bound {argument}) 1)
                 (defn main ())",
                Self::DECLARATIONS
            ));
            TextTemporaries::new(fixture.program())
                .may_be_borrowed_by(fixture.last_let_value("probe"))
        }
    }

    #[test]
    fn a_value_may_borrow_from_a_computed_argument_that_a_text_uses_as_a_place() {
        for argument in [
            "(text-of (name))",
            "(some (text-of (name)))",
            "(passed (text-of (name)))",
            "(do (println \"text\") (text-of (name)))",
            "(view-of (ref owned))",
            "(view-of (same lent))",
            "(number-of (+ 1 2))",
            "(copied (made))",
            "(some (copied (made)))",
        ] {
            assert!(TextFixture::may_be_borrowed_by(argument), "{argument}");
        }
    }

    #[test]
    fn a_value_borrows_from_no_argument_that_lasts_or_that_its_type_cannot_hold() {
        for argument in [
            "(text-of owned)",
            "(view-of lent)",
            "(number-of 5)",
            "(passed \"abc\")",
            "(text-length (text-of (name)))",
            "(size-of-text (name))",
            "(shouted (name))",
            "(len lent)",
            "(do (println \"text\") lent)",
        ] {
            assert!(!TextFixture::may_be_borrowed_by(argument), "{argument}");
        }
    }

    #[test]
    fn a_value_may_borrow_from_a_field_that_a_getter_copies() {
        for argument in [
            "(same-number (:w p))",
            "(same-number (ref (:w p)))",
            "(same-number (:x (:coin p)))",
            "(some (same-number (:w p)))",
            "(unwrapped (some (ref (:w p))))",
            "(number-of (:w p))",
            "(view-of (:name p))",
        ] {
            assert!(TextFixture::may_be_borrowed_by(argument), "{argument}");
        }
        for argument in [
            "(:w p)",
            "(ref (:w p))",
            "(+ 1 (:w p))",
            "(as-str (:name p))",
        ] {
            assert!(!TextFixture::may_be_borrowed_by(argument), "{argument}");
        }
    }

    #[test]
    fn a_value_may_borrow_from_a_literal_that_a_text_lends_as_mut() {
        for argument in [
            "(slot-of 5)",
            "(some (slot-of 5))",
            "(changed! (five))",
            "(changed! five-slot)",
        ] {
            assert!(TextFixture::may_be_borrowed_by(argument), "{argument}");
        }
        for argument in ["(number-of 5)", "(shared-five)", "(number 5)"] {
            assert!(!TextFixture::may_be_borrowed_by(argument), "{argument}");
        }
    }

    #[test]
    fn a_value_may_borrow_from_a_written_borrow_that_a_text_borrows() {
        assert!(TextFixture::may_be_borrowed_by(
            "(view-of-lent (len owned))"
        ));
        assert!(TextFixture::may_be_borrowed_by("(view-of owned)"));
        assert!(TextFixture::may_be_borrowed_by("(view-of (:name named))"));
        assert!(!TextFixture::may_be_borrowed_by("(number (len owned))"));
    }

    #[test]
    fn a_value_may_borrow_from_a_template_that_a_call_lends() {
        assert!(TextFixture::may_be_borrowed_by("(same title)"));
        assert!(!TextFixture::may_be_borrowed_by("(len title)"));
    }
}
