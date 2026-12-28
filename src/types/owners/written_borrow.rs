use super::loan::Loan;
use super::temporary_scope::TemporaryScope;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct WrittenBorrow<'e> {
    value: &'e TypedExpr,
}

impl<'e> WrittenBorrow<'e> {
    pub fn of(expr: &'e TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Borrow(_, value) => Some(Self { value }),
            _ => None,
        }
    }

    pub fn copied_loan(reference: &'e TypedExpr, scope: TemporaryScope) -> Loan<'e> {
        match Self::of(reference) {
            Some(borrow) => Loan::Copied {
                reference,
                value: borrow.value,
                scope,
            },
            None => Loan::Operand(reference, TemporaryScope::Statement),
        }
    }

    pub fn value(self) -> &'e TypedExpr {
        self.value
    }

    pub fn temporary(self) -> Option<&'e TypedExpr> {
        Loan::is_temporary(self.value).then_some(self.value)
    }

    pub fn borrows_a_borrow(self) -> bool {
        Self::of(self.value).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenBorrow;
    use crate::types::TypedProgramFixture;

    struct WrittenBorrowFixture {
        program: TypedProgramFixture,
    }

    impl WrittenBorrowFixture {
        const SOURCE: &str = "
            (type announced (fn ((ref str)) string))
            (defn announced (text) (str text))
            (defn written-borrow () (local t (ref (announced \"a\"))) t)
            (defn borrow-of-a-borrow () (local t (ref (ref (announced \"a\")))) t)
            (defn borrow-of-a-name (text) (local t (ref text)) t)
            (defn scrutinee-borrow () (local t (match (ref (announced \"ab\")) (x (len x)))) t)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TypedProgramFixture::new(Self::SOURCE),
            }
        }

        fn borrow(&self, function: &str) -> Option<WrittenBorrow<'_>> {
            WrittenBorrow::of(self.program.last_let_value(function))
        }

        fn takes_a_temporary(&self, function: &str) -> bool {
            (self.borrow(function)).is_some_and(|borrow| borrow.temporary().is_some())
        }

        fn borrows_a_borrow(&self, function: &str) -> bool {
            (self.borrow(function)).is_some_and(WrittenBorrow::borrows_a_borrow)
        }
    }

    #[test]
    fn names_the_temporary_that_a_written_borrow_takes() {
        let fixture = WrittenBorrowFixture::new();
        assert!(fixture.takes_a_temporary("written-borrow"));
        assert!(!fixture.takes_a_temporary("borrow-of-a-name"));
    }

    #[test]
    fn a_match_is_not_itself_a_written_borrow() {
        assert!((WrittenBorrowFixture::new().borrow("scrutinee-borrow")).is_none());
    }

    #[test]
    fn tells_a_borrow_of_a_borrow_from_a_borrow_of_a_value() {
        let fixture = WrittenBorrowFixture::new();
        assert!(fixture.borrows_a_borrow("borrow-of-a-borrow"));
        assert!(!fixture.borrows_a_borrow("written-borrow"));
    }
}
