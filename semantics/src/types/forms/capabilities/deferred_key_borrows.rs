use crate::types::key_borrow::KeyBorrow;

pub(in crate::types) trait DeferredKeyBorrows {
    fn defer_key_borrow(&mut self, borrow: KeyBorrow);
}
