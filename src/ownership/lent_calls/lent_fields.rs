use crate::ownership::loans::StoredParts;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct LentFields<'p> {
    parts: StoredParts<'p>,
}

impl<'p> LentFields<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            parts: StoredParts::new(program.declarations.types().structs()),
        }
    }

    pub fn are_passed_in(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| self.are_passed_by(&call))
            || (expr.children().into_iter()).any(|child| self.are_passed_in(child))
    }

    pub fn include(&self, argument: &TypedExpr) -> bool {
        matches!(
            &argument.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if argument.ty.is_reference() && !self.parts.are_references_in(&owner.ty, label)
        )
    }

    fn are_passed_by(&self, call: &PassedCall<'_>) -> bool {
        call.arguments.len() > 1
            && (call.arguments.iter()).any(|argument| self.include(&argument.value))
    }
}
