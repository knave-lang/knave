use crate::types::{Borrow, Type, TypedArgument};

pub(super) struct MutableReferencePassing<'t> {
    param: &'t Type,
}

impl<'t> MutableReferencePassing<'t> {
    pub(super) fn new(param: &'t Type) -> Self {
        Self { param }
    }

    pub(super) fn borrow(&self, argument: &TypedArgument) -> Option<Borrow> {
        if self.changes_a_shared_reference(argument) {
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

    fn changes_a_shared_reference(&self, argument: &TypedArgument) -> bool {
        let changes_any_type =
            matches!(self.param, Type::Mut(_, changed) if matches!(**changed, Type::Generic(_)));
        changes_any_type
            && argument.borrow == Borrow::None
            && matches!(argument.value.ty, Type::Ref(..))
    }

    fn passes_unborrowed_mutable_reference(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::None && matches!(argument.value.ty, Type::Mut(_, _))
    }
}
