use super::passing::{PassingFacts, PassingTables};
use super::ty::Type;
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use super::unifier::Unifier;
use crate::core::BindingId;

pub(super) struct ExpectedBorrow<'a> {
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> ExpectedBorrow<'a> {
    pub(super) fn new(tables: PassingTables<'a>, unifier: &'a Unifier) -> Self {
        Self { tables, unifier }
    }

    pub(super) fn fit(&self, value: TypedExpr, expected: &Type) -> FittedBorrow {
        if PassingFacts::new(self.tables, self.unifier).passes_as_written(&value) {
            return FittedBorrow::AsWritten(value);
        }
        let expected = self.unifier.substitution().resolve(expected);
        if !self.borrows(&value, &expected) {
            return FittedBorrow::AsWritten(value);
        }
        if expected.is_reference() {
            return FittedBorrow::Coerced(Self::coerced(value, expected));
        }
        if !self.tables.copy_rules().is_small_copy(&expected) {
            return FittedBorrow::AsWritten(value);
        }
        FittedBorrow::CopiedOut(Self::copied_out(value, expected))
    }

    fn borrows(&self, value: &TypedExpr, expected: &Type) -> bool {
        matches!(
            self.unifier.substitution().resolve(&value.ty),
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

pub(super) enum FittedBorrow {
    AsWritten(TypedExpr),
    Coerced(TypedExpr),
    CopiedOut(TypedExpr),
}

impl FittedBorrow {
    pub(super) fn coerced_local(&self) -> Option<BindingId> {
        match self {
            FittedBorrow::Coerced(value) => match value.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(local),
                _ => None,
            },
            FittedBorrow::AsWritten(_) | FittedBorrow::CopiedOut(_) => None,
        }
    }

    pub(super) fn into_value(self) -> TypedExpr {
        match self {
            FittedBorrow::AsWritten(value)
            | FittedBorrow::Coerced(value)
            | FittedBorrow::CopiedOut(value) => value,
        }
    }
}
