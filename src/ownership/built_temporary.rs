use super::promoted_constants::PromotedConstants;
use crate::types::{
    ParameterModes, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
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
                (control.tails().into_iter()).any(|branch| self.is_moved_out(branch))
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
}
