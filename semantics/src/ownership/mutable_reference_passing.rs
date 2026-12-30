use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct MutableReferencePassing<'t> {
    param: &'t Type,
}

impl<'t> MutableReferencePassing<'t> {
    pub(super) fn new(param: &'t Type) -> Self {
        Self { param }
    }

    pub(super) fn borrow(&self, argument: &TypedArgument) -> Option<Borrow> {
        if self.changes_a_reference_in_place(argument) {
            return Some(Borrow::Mutable);
        }
        if !Self::passes_unborrowed_mutable_reference(argument) {
            return None;
        }
        match self.param {
            Type::Mut(_, _) => Some(Borrow::Reborrow),
            Type::Ref(_, _) => Some(Borrow::Passthrough),
            _ => None,
        }
    }

    fn changes_a_reference_in_place(&self, argument: &TypedArgument) -> bool {
        let may_change_a_reference = matches!(
            self.param,
            Type::Mut(_, changed) if matches!(**changed, Type::Generic(_) | Type::Ref(..))
        );
        may_change_a_reference
            && argument.borrow == Borrow::None
            && Self::is_a_place_that_holds_a_reference(&argument.value)
    }

    fn is_a_place_that_holds_a_reference(value: &TypedExpr) -> bool {
        match (&value.kind, &value.ty) {
            (TypedExprKind::Leaf(TypedLeaf::Local(_)), Type::Ref(..)) => true,
            (_, Type::Ref(_, held)) => held.is_held_as_view() && value.is_place(),
            _ => false,
        }
    }

    fn passes_unborrowed_mutable_reference(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::None && matches!(argument.value.ty, Type::Mut(_, _))
    }
}
