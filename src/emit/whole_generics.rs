use super::generic_positions::GenericPositions;
use super::plan::EmitPlan;
use super::signature_slot::SignatureSlot;
use crate::core::{TypeExpr, TypeExprKind};
use crate::types::{GenericParam, Type, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(super) struct WholeGenerics {
    parameters: Vec<Option<usize>>,
    result: Option<usize>,
}

impl WholeGenerics {
    const BRANCH_TYPE: usize = 0;

    pub(super) fn of_callee(plan: &EmitPlan, callee: &TypedExpr) -> Self {
        let found = match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => (plan.definition(*binding))
                .and_then(|definition| {
                    Self::of_function(&definition.scheme.params, &definition.scheme.body)
                }),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Self::of_written_type(&template.type_expr)
            }
            _ => None,
        };
        found.unwrap_or_default()
    }

    pub(super) fn of_branches(count: usize) -> Self {
        Self {
            parameters: vec![Some(Self::BRANCH_TYPE); count],
            result: Some(Self::BRANCH_TYPE),
        }
    }

    fn of_function(generics: &[GenericParam], function: &Type) -> Option<Self> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let whole = |ty: &Type| {
            (generics.iter())
                .position(|each| matches!(ty.referent(), Type::Generic(id) if *id == each.id))
        };
        Some(Self {
            parameters: parameters.iter().map(whole).collect(),
            result: whole(result),
        })
    }

    fn of_written_type(type_expr: &TypeExpr) -> Option<Self> {
        let TypeExprKind::Where(binders, body) = type_expr.kind() else {
            return None;
        };
        let TypeExprKind::Function(_, parameters, result) = body.kind() else {
            return None;
        };
        let whole = |type_expr: &TypeExpr| {
            (binders.iter())
                .position(|binder| GenericPositions::is_the_variable(type_expr, binder.variable))
        };
        Some(Self {
            parameters: parameters.iter().map(whole).collect(),
            result: whole(result),
        })
    }

    pub(super) fn at(&self, slot: SignatureSlot) -> Option<usize> {
        match slot {
            SignatureSlot::Parameter(position) => self.parameters.get(position).copied().flatten(),
            SignatureSlot::Result => self.result,
        }
    }
}
