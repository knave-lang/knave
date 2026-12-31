use super::key_borrow::KeyBorrow;
use super::passing::PendingBorrow;

#[derive(Default)]
pub(super) struct DeferredBorrows {
    pub(super) of_arguments: Vec<PendingBorrow>,
    pub(super) of_keys: Vec<KeyBorrow>,
}
