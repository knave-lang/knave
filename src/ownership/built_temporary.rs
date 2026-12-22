use super::local_borrows::LocalBorrows;
use super::promoted_constants::PromotedConstants;
use crate::types::{
    ParameterModes, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub(super) struct BuiltTemporary<'p> {
    constants: PromotedConstants<'p>,
    modes: &'p ParameterModes,
}

impl<'p> BuiltTemporary<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            constants: PromotedConstants::new(program),
            modes: &program.ownership.parameter_modes,
        }
    }

    pub(super) fn is_built_by(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Control(control) => {
                (Self::branch_values(control).into_iter()).any(|branch| self.is_moved_out(branch))
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                !owner.ty.is_reference() && self.is_built_by(owner)
            }
            _ => self.constants.dropped_temporary(value).is_some(),
        }
    }

    fn is_moved_out(&self, branch: &TypedExpr) -> bool {
        match branch.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                !branch.ty.is_reference() && !self.modes.borrows(binding)
            }
            _ => self.is_built_by(branch),
        }
    }

    pub(super) fn branch_values(control: &TypedControl) -> Vec<&TypedExpr> {
        match control {
            TypedControl::Block(block) => LocalBorrows::tail_of(block).into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then, otherwise],
            TypedControl::Match(matched) => (matched.arms.iter())
                .filter_map(|arm| LocalBorrows::tail_of(&arm.body))
                .collect(),
        }
    }
}
