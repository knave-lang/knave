use crate::core::ReferenceKind;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct PassedReference;

impl PassedReference {
    pub(super) fn holds(program: &TypedProgram, kind: ReferenceKind, value: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(binding)) = &value.kind else {
            return false;
        };
        program.ownership.parameter_modes.borrows(*binding)
            && matches!(
                (kind, &value.ty),
                (ReferenceKind::Shared, Type::Ref(_, _))
                    | (ReferenceKind::Mutable, Type::Mut(_, _))
            )
    }
}
