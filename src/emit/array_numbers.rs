use super::constructed_values::ConstructedValues;
use super::plan::EmitPlan;
use super::slice_types::SliceTypes;
use crate::core::Literal;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct ArrayNumbers<'a> {
    types: SliceTypes<'a>,
    values: ConstructedValues<'a>,
}

impl<'a> ArrayNumbers<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            types: SliceTypes::new(program),
            values: ConstructedValues::new(program, plan),
        }
    }

    pub(super) fn of<'e>(&self, array: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match self.types.borrowed(&array.ty) {
            Some(_) => self.open_numbers(array),
            None => Vec::new(),
        }
    }

    fn open_numbers<'e>(&self, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        if self.types.is_fixed_by_any_value(&value.ty) {
            return Vec::new();
        }
        let parts = match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(_))) => return vec![value],
            TypedExprKind::Control(control) => control.results(),
            _ => self.values.parts(value).unwrap_or_default(),
        };
        parts
            .into_iter()
            .flat_map(|part| self.open_numbers(part))
            .collect()
    }
}
