use super::passing::{PassingFacts, PassingTables};
use super::ty::Type;
use super::typed::{TypedExpr, TypedExprKind};
use super::unifier::Unifier;

pub(super) struct ExpectedBorrow<'a> {
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> ExpectedBorrow<'a> {
    pub(super) fn new(tables: PassingTables<'a>, unifier: &'a Unifier) -> Self {
        Self { tables, unifier }
    }

    pub(super) fn fit(&self, value: TypedExpr, expected: &Type) -> TypedExpr {
        if PassingFacts::new(self.tables, self.unifier).passes_as_written(&value) {
            return value;
        }
        let expected = self.unifier.resolve(expected);
        if !self.borrows(&value, &expected) {
            return value;
        }
        if expected.is_reference() {
            return Self::coerced(value, expected);
        }
        if !self.tables.copy_rules().is_small_copy(&expected) {
            return value;
        }
        Self::copied_out(value, expected)
    }

    fn borrows(&self, value: &TypedExpr, expected: &Type) -> bool {
        matches!(
            self.unifier.resolve(&value.ty),
            Type::Ref(_, referent) if *referent == *expected
        )
    }

    fn coerced(value: TypedExpr, expected: Type) -> TypedExpr {
        TypedExpr {
            ty: expected,
            ..value
        }
    }

    fn copied_out(value: TypedExpr, expected: Type) -> TypedExpr {
        let span = value.span;
        TypedExpr {
            kind: TypedExprKind::Deref(Box::new(value)),
            ty: expected,
            span,
        }
    }
}
