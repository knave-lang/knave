use super::passing_tables::PassingTables;
use crate::types::held_view_borrow::{HeldViewBorrow, PassedReference};
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unifier::Unifier;

pub(super) struct ViewArgumentBorrows<'a> {
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> ViewArgumentBorrows<'a> {
    pub(super) fn new(tables: PassingTables<'a>, unifier: &'a Unifier) -> Self {
        Self { tables, unifier }
    }

    pub(super) fn write_borrows(&self, callee: &mut TypedExpr, arguments: &mut [TypedArgument]) {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(_)) = callee.kind {
            return;
        }
        let Some(parameters) = callee.ty.parameters() else {
            return;
        };
        let views = HeldViewBorrow::new(self.tables.declarations.types());
        let positions = views.borrowed_positions(parameters, arguments, |passed| {
            self.callee_holds(callee, passed)
        });
        HeldViewBorrow::write_borrows(&mut callee.ty, arguments, &positions);
    }

    fn callee_holds(&self, callee: &TypedExpr, passed: &PassedReference<'_>) -> bool {
        !matches!(passed.referent, Type::Generic(_))
            && (self.tables.collected.body_held_types).call_holds(
                callee,
                passed.passed,
                self.unifier,
            )
    }
}
