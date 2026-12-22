use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct StoredReferences<'p> {
    program: &'p TypedProgram,
}

impl<'p> StoredReferences<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn path_root(path: &TypedExpr) -> &TypedExpr {
        match &path.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::path_root(owner),
            _ => path,
        }
    }

    pub fn lie_on(&self, path: &TypedExpr) -> bool {
        match &path.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                self.are_read_by(path) || self.lie_on(owner)
            }
            _ => false,
        }
    }

    pub fn are_read_by(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.are_stored_in(&owner.ty, &label.name)
            }
            _ => false,
        }
    }

    fn are_stored_in(&self, owner: &Type, field: &str) -> bool {
        self.program
            .declarations
            .types()
            .structs()
            .behind(owner)
            .is_some_and(|found| found.definition.holds_reference_in(field, found.arguments))
    }
}
