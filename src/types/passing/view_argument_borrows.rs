use super::passing_tables::PassingTables;
use crate::core::ReferenceKind;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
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
        let TypedExprKind::Leaf(TypedLeaf::Global(_)) = callee.kind else {
            return;
        };
        let Some(parameters) = callee.ty.parameters() else {
            return;
        };
        for (parameter, argument) in parameters.iter().zip(arguments) {
            if self.borrows_held_view(callee, parameter, argument) {
                Self::write_borrow(argument);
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
        argument.borrow == Borrow::Shared
            && value.is_reference()
            && (self.tables.declared_types()).is_unsized(value.innermost_referent())
            && matches!(parameter, Type::Ref(_, referent) if **referent == *value)
            && (self.tables.collected.body_held_types).call_holds(callee, value, self.unifier)
    }

    fn write_borrow(argument: &mut TypedArgument) {
        let value = argument.value.clone();
        argument.value = TypedExpr {
            ty: Type::shared(value.ty.clone()),
            span: value.span,
            kind: TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(value)),
        };
        argument.borrow = Borrow::None;
    }
}
