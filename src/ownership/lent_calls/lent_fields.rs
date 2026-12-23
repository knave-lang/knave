use crate::ownership::loans::StoredParts;
use crate::types::{
    Borrow, PassedCall, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct LentFields<'p> {
    program: &'p TypedProgram,
    parts: StoredParts<'p>,
}

impl<'p> LentFields<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            parts: StoredParts::new(program.declarations.types()),
        }
    }

    pub fn include(&self, argument: &TypedExpr) -> bool {
        matches!(
            &argument.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if argument.ty.is_reference() && !self.parts.are_references_in(&owner.ty, label)
        )
    }

    pub fn are_owned_by_a_local(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => !place.ty.is_reference(),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                !self.parts.are_references_in(&owner.ty, label) && self.are_owned_by_a_local(owner)
            }
            _ => PassedCall::of(place).is_some_and(|call| self.are_lent_by_a_call(&call)),
        }
    }

    fn are_lent_by_a_call(&self, call: &PassedCall<'_>) -> bool {
        (call.arguments.iter())
            .filter(|argument| argument.borrow == Borrow::Shared)
            .any(|argument| {
                !self.program.type_holds_borrow(&argument.value.ty)
                    && self.are_owned_by_a_local(&argument.value)
            })
    }
}
