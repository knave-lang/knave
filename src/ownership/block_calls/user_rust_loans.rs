use crate::ownership::regions::{UserRust, UserRustTypes};
use crate::types::owners::LendingExpression;
use crate::types::{BorrowingTypes, TypedExpr, TypedProgram};

pub(super) struct UserRustLoans<'p> {
    user_rust_types: UserRustTypes<'p>,
    borrowing_types: BorrowingTypes<'p>,
}

impl<'p> UserRustLoans<'p> {
    pub(super) fn of(program: &'p TypedProgram) -> Self {
        Self {
            user_rust_types: UserRustTypes::of(UserRust::of(program)),
            borrowing_types: BorrowingTypes::of(program),
        }
    }

    pub(super) fn may_hide_a_temporary_in(&self, value: &TypedExpr) -> bool {
        if self.borrowing_types.keeps_borrow(&value.ty) {
            (value.children().into_iter()).any(|part| self.may_hide_a_temporary_in(part))
        } else {
            self.user_rust_types.occur_in(&value.ty) && LendingExpression::new(value).may_lend()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UserRustLoans;
    use crate::ownership::lambda_source::LambdaSource;

    struct LoanFixture;

    impl LoanFixture {
        fn may_hide_a_temporary(value: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "(deftype letters (rust \"std::str::Chars<'_>\"))\n(def letters-of (rust \"{{0}}.chars()\" (fn ((ref str)) letters)))\n(def each-letter (rust \"{{0}}\" (fn (letters) (iterator char))))\n(def count-of (rust \"{{0}}.count()\" (fn (letters) usize)))\n(defn main ()\n  (local word (str \"a\" 1))\n  (local found {value})\n  (println (len word)))"
            ));
            UserRustLoans::of(source.program()).may_hide_a_temporary_in(source.bound("found"))
        }
    }

    #[test]
    fn a_rust_type_of_the_program_may_hide_a_temporary_that_it_borrows() {
        for value in [
            "(letters-of (as-str (str \"b\" 2)))",
            "(each-letter (letters-of (as-str (str \"b\" 2))))",
            "(some (letters-of (as-str (str \"b\" 2))))",
        ] {
            assert!(LoanFixture::may_hide_a_temporary(value), "{value}");
        }
    }

    #[test]
    fn a_borrowed_local_and_an_owned_result_hide_none() {
        for value in [
            "(letters-of (as-str word))",
            "(count-of (letters-of (as-str (str \"b\" 2))))",
            "(iter (vec 1 2))",
            "(collect (map (iter (vec 1 2)) (fn (x) (+ x 1))))",
            "(as-str (str \"b\" 2))",
        ] {
            assert!(!LoanFixture::may_hide_a_temporary(value), "{value}");
        }
    }
}
