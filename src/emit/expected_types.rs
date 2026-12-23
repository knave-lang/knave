use super::fragment::Code;
use super::generic_callees::GenericCallees;
use super::open_literals::OpenLiterals;
use super::slice_coercions::SliceCoercions;
use super::type_context::TypeContext;
use super::types::RustTypes;
use crate::types::{TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct ExpectedTypes<'a> {
    open_literals: OpenLiterals,
    slice_coercions: Option<SliceCoercions<'a>>,
}

impl<'a> ExpectedTypes<'a> {
    pub(super) fn of<'c>(
        program: &'a TypedProgram,
        callees: &GenericCallees<'c>,
        item: &'a TypedExpr,
    ) -> Self
    where
        'c: 'a,
    {
        Self {
            open_literals: OpenLiterals::of(program, callees, item),
            slice_coercions: Some(SliceCoercions::of(program, callees.plan(), item)),
        }
    }

    pub(super) fn literal_context(&self, literal: &TypedExpr, context: TypeContext) -> TypeContext {
        if self.open_literals.contains(literal) {
            TypeContext::Unknown
        } else {
            context
        }
    }

    pub(super) fn cast_unless_coerced(
        &self,
        expr: &TypedExpr,
        types: &RustTypes<'_>,
        code: Code,
    ) -> Code {
        match &self.slice_coercions {
            Some(coercions) => coercions.cast_unless_coerced(expr, types, code),
            None => code,
        }
    }
}
