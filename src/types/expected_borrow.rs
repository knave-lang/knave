use super::copy::CopyRules;
use super::passing::PassingFacts;
use super::ty::Type;
use super::typed::{TypedExpr, TypedExprKind};

pub(super) struct ExpectedBorrow<'a> {
    facts: PassingFacts<'a>,
    copy_rules: CopyRules<'a>,
}

impl<'a> ExpectedBorrow<'a> {
    pub(super) fn new(facts: PassingFacts<'a>, copy_rules: CopyRules<'a>) -> Self {
        Self { facts, copy_rules }
    }

    pub(super) fn fit(&self, value: TypedExpr, found: &Type, expected: Type) -> TypedExpr {
        let borrows_expected = matches!(found, Type::Ref(_, referent) if **referent == expected);
        if !borrows_expected || self.facts.passes_as_written(&value) {
            return value;
        }
        if expected.is_reference() {
            return Self::coerced(value, expected);
        }
        if !self.copy_rules.is_small_copy(&expected) {
            return value;
        }
        Self::copied_out(value, expected)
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
