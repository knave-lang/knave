use crate::core::ParsedTemplate;
use crate::types::{
    Borrow, OwnedPlace, ReceiverKind, Type, TypedArgument, TypedExpr, TypedExprKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::emit) enum ArgumentRole {
    Receiver,
    BorrowedReceiver,
    FieldOwner,
    IndexReceiver,
    Borrowed,
    Formatted,
    MutPlace,
    Coerced,
    DerefCoerced,
    Ordinary,
}

impl ArgumentRole {
    pub(super) fn unwritten(
        template: &ParsedTemplate,
        position: usize,
        argument: &TypedArgument,
    ) -> Self {
        if template.indexes(position) {
            Self::IndexReceiver
        } else if template.dereferences(position) && OwnedPlace::of(argument).is_some() {
            Self::MutPlace
        } else if template.borrows(position) {
            Self::Borrowed
        } else {
            Self::Ordinary
        }
    }

    pub(in crate::emit) fn reads_a_member(self) -> bool {
        matches!(
            self,
            ArgumentRole::Receiver | ArgumentRole::BorrowedReceiver | ArgumentRole::FieldOwner
        )
    }

    pub(in crate::emit) fn dereferences_a_static(self) -> bool {
        self.reads_a_member() || self == ArgumentRole::DerefCoerced
    }

    pub(in crate::emit) fn writes_borrow_prefix(self, argument: &TypedArgument) -> bool {
        argument.lends_its_value() && !self.borrows_by_itself(argument.borrow)
    }

    pub(in crate::emit) fn borrow_prefix(self, argument: &TypedArgument) -> Option<String> {
        match self {
            ArgumentRole::MutPlace => None,
            _ => self.written_prefix(argument),
        }
    }

    fn written_prefix(self, argument: &TypedArgument) -> Option<String> {
        let writes_borrow = self.writes_borrow_prefix(argument);
        match argument.borrow {
            Borrow::Shared if writes_borrow => Some("&".to_string()),
            Borrow::Mutable if writes_borrow => Some("&mut ".to_string()),
            Borrow::Deref(_) | Borrow::Collapse(_) => self
                .dereferenced_layers(argument)
                .map(|levels| "*".repeat(levels)),
            _ => None,
        }
    }

    pub(in crate::emit) fn dereferenced_layers(self, argument: &TypedArgument) -> Option<usize> {
        let autodereferences = matches!(
            self,
            ArgumentRole::FieldOwner | ArgumentRole::Coerced | ArgumentRole::Formatted
        );
        match argument.borrow {
            Borrow::Deref(levels) => Some(levels),
            _ => argument
                .layers_collapsed_onto_a_shared_reference()
                .filter(|_| !autodereferences),
        }
    }

    pub(in crate::emit) fn reborrowed_reference(
        self,
        argument: &TypedArgument,
    ) -> Option<&TypedExpr> {
        match &argument.value.kind {
            TypedExprKind::Deref(reference)
                if argument.borrow == Borrow::Shared
                    && !self.borrows_by_itself(argument.borrow)
                    && matches!(reference.ty, Type::Ref(..)) =>
            {
                Some(reference)
            }
            _ => None,
        }
    }

    fn borrows_by_itself(self, borrow: Borrow) -> bool {
        matches!(
            (self, borrow),
            (
                ArgumentRole::Receiver
                    | ArgumentRole::BorrowedReceiver
                    | ArgumentRole::FieldOwner
                    | ArgumentRole::IndexReceiver,
                Borrow::Shared | Borrow::Mutable,
            ) | (
                ArgumentRole::Borrowed | ArgumentRole::Formatted,
                Borrow::Shared
            )
        )
    }
}

impl From<ReceiverKind> for ArgumentRole {
    fn from(kind: ReceiverKind) -> Self {
        match kind {
            ReceiverKind::Owned => ArgumentRole::Receiver,
            ReceiverKind::Shared | ReceiverKind::Mutable => ArgumentRole::BorrowedReceiver,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trait_receiver_is_borrowed_unless_the_method_owns_it() {
        for (kind, role) in [
            (ReceiverKind::Owned, ArgumentRole::Receiver),
            (ReceiverKind::Shared, ArgumentRole::BorrowedReceiver),
            (ReceiverKind::Mutable, ArgumentRole::BorrowedReceiver),
        ] {
            assert_eq!(ArgumentRole::from(kind), role);
        }
    }
}
