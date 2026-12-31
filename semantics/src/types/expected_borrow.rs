use super::coercions::Coercions;
use super::expectation::SharedLayers;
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

    pub(super) fn fit_behind_every_layer(&self, value: TypedExpr, inferred: &Type) -> FittedBorrow {
        if !value.ty.is_reference() || !inferred.is_reference() {
            return self.fit(value, inferred);
        }
        let expected = self.unifier.resolve(inferred);
        let found = self.unifier.resolve(&value.ty);
        let is_deeper = found.reference_depth() > expected.reference_depth() + 1;
        if is_deeper && SharedLayers::of(&found).cover(&expected) {
            FittedBorrow::Coerced(Self::coerced(value, expected))
        } else {
            self.fit(value, inferred)
        }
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

pub(super) enum FittedBorrow {
    AsWritten(TypedExpr),
    Coerced(TypedExpr),
    CopiedOut(TypedExpr),
}

impl FittedBorrow {
    pub(super) fn recorded_in(self, coercions: &mut Coercions) -> TypedExpr {
        coercions.record_local(self.coerced_local());
        self.into_value()
    }

    fn coerced_local(&self) -> Option<BindingId> {
        match self {
            FittedBorrow::Coerced(value) => match value.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(local),
                _ => None,
            },
            FittedBorrow::AsWritten(_) | FittedBorrow::CopiedOut(_) => None,
        }
    }

    fn into_value(self) -> TypedExpr {
        match self {
            FittedBorrow::AsWritten(value)
            | FittedBorrow::Coerced(value)
            | FittedBorrow::CopiedOut(value) => value,
        }
    }
}
