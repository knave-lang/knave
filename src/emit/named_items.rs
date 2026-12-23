use super::constructed_values::ConstructedValues;
use super::plan::EmitPlan;
use super::slice_types::SliceTypes;
use crate::core::Literal;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct NamedItems<'a> {
    types: SliceTypes<'a>,
    values: ConstructedValues<'a>,
}

impl<'a> NamedItems<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            types: SliceTypes::new(program),
            values: ConstructedValues::new(program, plan),
        }
    }

    pub(super) fn fill(&self, array: &TypedExpr) -> bool {
        let Some(slice) = self.types.borrowed(&array.ty) else {
            return false;
        };
        self.types.is_fixed_by_any_value(slice)
            || (self.types.is_nameable(slice) && self.has_its_type(array))
    }

    fn has_its_type(&self, value: &TypedExpr) -> bool {
        matches!(value.ty, Type::Primitive(_))
            || matches!(
                value.kind,
                TypedExprKind::Leaf(TypedLeaf::Literal(_) | TypedLeaf::Global(_))
            )
            || self.types.is_fixed_by_any_value(&value.ty)
            || self.is_an_annotated_local(value)
            || self
                .values
                .parts(value)
                .is_some_and(|parts| parts.into_iter().all(|part| self.has_its_type(part)))
    }

    fn is_an_annotated_local(&self, value: &TypedExpr) -> bool {
        Self::is_local(value) && matches!(value.ty, Type::Named(..))
    }

    pub(super) fn borrow_a_temporary(&self, array: &TypedExpr) -> bool {
        self.types.borrowed(&array.ty).is_some()
            && self
                .values
                .parts(array)
                .is_some_and(|items| items.into_iter().any(|item| self.holds_a_temporary(item)))
    }

    fn holds_a_temporary(&self, value: &TypedExpr) -> bool {
        self.values.parts(value).is_some_and(|parts| {
            Self::borrows_a_temporary(value)
                || parts.into_iter().any(|part| self.holds_a_temporary(part))
        })
    }

    fn borrows_a_temporary(value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Borrow(_, place) => !Self::is_local(place),
            _ => matches!(value.ty, Type::Ref(..)),
        }
    }

    fn is_local(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
    }

    pub(super) fn numbers<'e>(&self, array: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match self.types.borrowed(&array.ty) {
            Some(_) => self.open_numbers(array),
            None => Vec::new(),
        }
    }

    fn open_numbers<'e>(&self, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        if Self::is_number(value) {
            return vec![value];
        }
        if self.types.is_fixed_by_any_value(&value.ty) {
            return Vec::new();
        }
        let parts = self.values.parts(value).unwrap_or_default();
        parts
            .into_iter()
            .flat_map(|part| self.open_numbers(part))
            .collect()
    }

    fn is_number(value: &TypedExpr) -> bool {
        matches!(
            value.kind,
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(_)))
        )
    }
}
