use super::loans::StoredParts;
use super::promoted_constants::PromotedConstants;
use crate::types::{
    ParameterModes, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct BuiltTemporary<'p> {
    constants: PromotedConstants<'p>,
    modes: &'p ParameterModes,
    parts: StoredParts<'p>,
}

impl<'p> BuiltTemporary<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            constants: PromotedConstants::new(program),
            modes: &program.ownership.parameter_modes,
            parts: StoredParts::new(program.declarations.types()),
        }
    }

    pub(super) fn is_built_by(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Control(control) => {
                (control.tails().into_iter()).any(|branch| self.is_moved_out(branch))
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                !self.parts.are_read_through(owner) && self.is_built_by(owner)
            }
            TypedExprKind::Struct(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Try { .. } => !self.constants.is_promoted(value),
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
