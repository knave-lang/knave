use crate::types::forms::KeyBorrow;

pub(in crate::types) trait DeferredKeyBorrows {
    fn defer_key_borrow(&mut self, borrow: KeyBorrow);
}
