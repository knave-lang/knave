use super::shared_group::SharedGroup;
use crate::types::callee_borrows::CalleeBorrows;

pub(in crate::types) struct SharedCall<'a> {
    pub(in crate::types) group: &'a SharedGroup,
    pub(in crate::types) callee: CalleeBorrows<'a>,
}
