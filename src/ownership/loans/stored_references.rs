use super::declared_parts::{DeclaredPart, DeclaredParts};
use crate::core::BindingId;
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

    pub fn absent_from(&self, read: &TypedExpr) -> usize {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &read.kind else {
            return 0;
        };
        self.program
            .declarations
            .types()
            .structs()
            .behind(&owner.ty)
            .and_then(|found| {
                found
                    .definition
                    .instantiated_field(&label.name, found.arguments)
            })
            .filter(Type::is_reference)
            .map_or(0, |stored| {
                let typed = read.ty.reference_depth();
                typed.saturating_sub(stored.reference_depth())
            })
    }

    pub fn part_read_by(&self, read: &TypedExpr) -> Option<DeclaredPart<'p>> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &read.kind else {
            return None;
        };
        let owner = Self::declared_type(&owner.ty)?;
        DeclaredParts::new(self.program).of_field(owner, &label.name)
    }

    fn declared_type(ty: &Type) -> Option<BindingId> {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::declared_type(inner),
            Type::Named(named, _) => Some(*named),
            _ => None,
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
