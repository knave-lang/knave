use crate::types::key_borrow::KeyBorrow;
use crate::types::passing::PendingBorrow;

#[derive(Default)]
pub(in crate::types) struct DeferredBorrows {
    pub(in crate::types) of_arguments: Vec<PendingBorrow>,
    pub(in crate::types) of_keys: Vec<KeyBorrow>,
}
