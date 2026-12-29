use super::borrowing_types::BorrowingTypes;
use crate::core::LeftTemporaries;
use crate::types::{
    Borrow, ClauseChoice, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub(super) struct TextTemporaries<'p> {
    program: &'p TypedProgram,
    borrowing: BorrowingTypes<'p>,
}

impl<'p> TextTemporaries<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            borrowing: BorrowingTypes::new(program),
        }
    }

    pub(super) fn may_be_borrowed_by(&self, value: &TypedExpr) -> bool {
        self.borrowing.may_include_or_leave_open(&value.ty) && self.may_lend_inside(value)
    }

    pub(super) fn may_follow(&self, template: &TypedExpr) -> bool {
        self.may_be_left_by(template, &LeftTemporaries::beside_places())
    }

    fn may_lend_inside(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| self.may_be_borrowed_by_the_result(call))
            || (value.children().into_iter()).any(|part| self.may_lend_inside(part))
    }

    fn may_be_borrowed_by_the_result(&self, call: PassedCall) -> bool {
        (call.callee.ty.parts().last())
            .is_some_and(|result| self.borrowing.may_include_or_leave_open(result))
            && self.may_be_left_by(
                call.callee,
                &LeftTemporaries::beside_computed(Self::computed_arguments(call)),
            )
    }

    fn may_be_left_by(&self, template: &TypedExpr, left: &LeftTemporaries) -> bool {
        ClauseChoice::new(self.program)
            .read_selected_template(template, false, |parsed| left.may_follow(parsed))
    }

    fn computed_arguments(call: PassedCall) -> Vec<usize> {
        (0..call.arguments.len())
            .filter(|position| Self::is_computed_and_taken(&call.arguments[*position]))
            .collect()
    }

    fn is_computed_and_taken(TypedArgument { value, borrow, .. }: &TypedArgument) -> bool {
        !matches!(borrow, Borrow::Shared | Borrow::Mutable)
            && !matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_)))
            && !value.is_place()
    }
}

#[cfg(test)]
mod tests {
    use super::TextTemporaries;
    use crate::types::TypedProgramFixture;

    struct TextFixture;

    impl TextFixture {
        const DECLARATIONS: &str = "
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
            (def copied (rust \"{0}.clone()\" (where ((a clone)) (fn (a) a))))
            (type text-length (fn ((ref str)) int))
            (defn text-length (text) (len text))";

        fn may_be_borrowed_by(argument: &str) -> bool {
            let fixture = TypedProgramFixture::new(&format!(
                "{} (type probe (where ((a clone)) (fn (string (ref string) (fn () a)) int)))
                 (defn probe (owned lent made) (local bound {argument}) 1)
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
        ] {
            assert!(!TextFixture::may_be_borrowed_by(argument), "{argument}");
        }
    }
}
