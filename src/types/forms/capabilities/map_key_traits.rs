use std::rc::Rc;

use crate::core::BindingId;
use crate::types::collection::Collection;

pub(in crate::types) trait MapKeyTraits {
    fn key_traits(&self, map: &Collection) -> Rc<[BindingId]>;
}
