use super::receiver_place::ReceiverPlace;
use super::trait_receiver::PathReceiver;
use crate::core::ReferenceKind;
use crate::ownership::ReceiverLoan;
use crate::types::ReceiverKind;

#[derive(Clone, Copy)]
pub(super) enum TraitCallForm {
    Function,
    Method(ReceiverKind),
    OwnedPath,
    BorrowedPath(ReferenceKind, PathReceiver),
    LayeredPath(PathReceiver),
}

impl TraitCallForm {
    pub(super) fn naming_the_trait(
        kind: ReceiverKind,
        receiver: PathReceiver,
        place: &ReceiverPlace,
    ) -> Self {
        match kind {
            ReceiverKind::Owned => Self::OwnedPath,
            ReceiverKind::Shared if place.lets_rust_remove_its_layers() => {
                Self::LayeredPath(receiver)
            }
            ReceiverKind::Shared => Self::BorrowedPath(ReferenceKind::Shared, receiver),
            ReceiverKind::Mutable => Self::BorrowedPath(ReferenceKind::Mutable, receiver),
        }
    }

    pub(super) fn lending_a_changed_receiver_last(self) -> Self {
        match self {
            Self::BorrowedPath(ReferenceKind::Mutable, _) => Self::Method(ReceiverKind::Mutable),
            form => form,
        }
    }

    pub(super) fn changes_its_receiver_by_path(self) -> bool {
        matches!(self, Self::BorrowedPath(ReferenceKind::Mutable, _))
    }

    pub(super) fn receiver_loan(self) -> ReceiverLoan {
        match self {
            Self::Function
            | Self::Method(ReceiverKind::Owned)
            | Self::OwnedPath
            | Self::BorrowedPath(ReferenceKind::Mutable, PathReceiver::Implementor) => {
                ReceiverLoan::AsAnyArgument
            }
            Self::BorrowedPath(ReferenceKind::Mutable, PathReceiver::BoxedObject) => {
                ReceiverLoan::BeforeTheArguments
            }
            Self::Method(ReceiverKind::Shared | ReceiverKind::Mutable)
            | Self::BorrowedPath(ReferenceKind::Shared, _)
            | Self::LayeredPath(_) => ReceiverLoan::AfterTheArguments,
        }
    }
}
