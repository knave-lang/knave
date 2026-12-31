use crate::core::BindingId;
use crate::types::passing::{PassingFacts, PassingTables};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unification::Unifier;

pub(in crate::types) struct ExpectedBorrow<'a> {
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> ExpectedBorrow<'a> {
    pub(in crate::types) fn new(tables: PassingTables<'a>, unifier: &'a Unifier) -> Self {
        Self { tables, unifier }
    }

    pub(in crate::types) fn fit(&self, value: TypedExpr, expected: &Type) -> FittedBorrow {
        if PassingFacts::new(self.tables, self.unifier).passes_as_written(&value) {
            return FittedBorrow::AsWritten(value);
        }
        let expected = self.unifier.resolve(expected);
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

pub(in crate::types) enum FittedBorrow {
    AsWritten(TypedExpr),
    Coerced(TypedExpr),
    CopiedOut(TypedExpr),
}

impl FittedBorrow {
    pub(in crate::types) fn coerced_local(&self) -> Option<BindingId> {
        match self {
            FittedBorrow::Coerced(value) => match value.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(local),
                _ => None,
            },
            FittedBorrow::AsWritten(_) | FittedBorrow::CopiedOut(_) => None,
        }
    }

    pub(in crate::types) fn into_value(self) -> TypedExpr {
        match self {
            FittedBorrow::AsWritten(value)
            | FittedBorrow::Coerced(value)
            | FittedBorrow::CopiedOut(value) => value,
        }
    }
}
