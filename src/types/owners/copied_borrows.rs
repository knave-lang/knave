use crate::types::Type;

pub trait CopiedBorrows {
    fn may_copy_a_borrow(&self, copied: &Type) -> bool;
}
