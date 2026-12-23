use crate::ownership::loans::StoredParts;
use crate::types::{TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct LentFields<'p> {
    parts: StoredParts<'p>,
}

impl<'p> LentFields<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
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
}
