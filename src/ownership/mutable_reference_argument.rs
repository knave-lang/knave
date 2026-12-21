use crate::types::{Borrow, Type, TypedArgument};

pub(super) struct MutableReferenceArgument<'t> {
    param: &'t Type,
}

impl<'t> MutableReferenceArgument<'t> {
    pub(super) fn new(param: &'t Type) -> Self {
        Self { param }
    }

    pub(super) fn borrow(&self, argument: &TypedArgument) -> Option<Borrow> {
        if !Self::passes_unborrowed_mutable_reference(argument) {
            return None;
        }
        match self.param {
            Type::Mut(_, _) => Some(Borrow::Reborrow),
            Type::Ref(_, _) => Some(Borrow::Passthrough),
            _ => None,
        }
    }

    fn passes_unborrowed_mutable_reference(argument: &TypedArgument) -> bool {
        argument.borrow == Borrow::None && matches!(argument.value.ty, Type::Mut(_, _))
    }
}
