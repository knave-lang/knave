use crate::types::body_held_types::BodyHeldTypes;
use crate::types::declarations::TypeDeclarations;
use crate::types::held_view_borrow::{HeldViewBorrow, PassedReference};
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unifier::Unifier;

pub(in crate::types) struct ViewArgumentBorrows<'a> {
    types: &'a TypeDeclarations,
    body_held_types: &'a BodyHeldTypes,
    unifier: &'a Unifier,
}

impl<'a> ViewArgumentBorrows<'a> {
    pub(in crate::types) fn new(
        types: &'a TypeDeclarations,
        body_held_types: &'a BodyHeldTypes,
        unifier: &'a Unifier,
    ) -> Self {
        Self {
            types,
            body_held_types,
            unifier,
        }
    }

    pub(in crate::types) fn write_borrows(
        &self,
        callee: &mut TypedExpr,
        arguments: &mut [TypedArgument],
    ) {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(_)) = callee.kind {
            return;
        }
        let Some(parameters) = callee.ty.parameters() else {
            return;
        };
        let views = HeldViewBorrow::new(self.types);
        let positions = views.borrowed_positions(parameters, arguments, |passed| {
            self.callee_holds(callee, passed)
        });
        HeldViewBorrow::write_borrows(&mut callee.ty, arguments, &positions);
    }

    fn callee_holds(&self, callee: &TypedExpr, passed: &PassedReference<'_>) -> bool {
        !matches!(passed.referent, Type::Generic(_))
            && (self.body_held_types).call_holds(callee, passed.passed, self.unifier)
    }
}
