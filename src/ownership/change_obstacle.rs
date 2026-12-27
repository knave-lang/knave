use crate::core::BindingId;

pub(super) enum ChangeObstacle {
    BorrowedField,
    SharedBorrow,
    Definition(BindingId),
    Copy,
}
