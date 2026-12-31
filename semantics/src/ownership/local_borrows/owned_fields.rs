use crate::ownership::part_types::PartTypes;
use crate::types::{TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct OwnedFields<'p> {
    program: &'p TypedProgram,
}

impl<'p> OwnedFields<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn owner_of<'e>(&self, read: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &read.kind else {
            return Some(read);
        };
        let part = PartTypes::new(self.program.declarations.types())
            .at(owner.ty.innermost_referent(), label)?;
        (!part.is_reference())
            .then(|| self.owner_of(owner))
            .flatten()
    }
}
