use crate::core::BindingId;

pub(in crate::ownership) enum ChangeObstacle {
    BorrowedField,
    SharedBorrow,
    Definition(BindingId),
    Copy,
}
