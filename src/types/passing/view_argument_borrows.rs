use super::passing_tables::PassingTables;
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

    pub(super) fn write_borrows(&self, callee: &TypedExpr, arguments: &mut [TypedArgument]) {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(_)) = callee.kind {
            return;
        }
        let Some(parameters) = callee.ty.parameters() else {
            return;
        };
        for (parameter, argument) in parameters.iter().zip(arguments) {
            if self.borrows_held_view(callee, parameter, argument) {
                argument.write_shared_borrow();
            }
        }
    }

    fn borrows_held_view(
        &self,
        callee: &TypedExpr,
        parameter: &Type,
        argument: &TypedArgument,
    ) -> bool {
        let value = &argument.value.ty;
        argument.passes_reference_as_is(parameter)
            && (self.tables.declared_types()).is_held_as_view(value.innermost_referent())
            && (self.tables.collected.body_held_types).call_holds(callee, value, self.unifier)
    }
}
