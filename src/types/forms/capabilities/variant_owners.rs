use std::rc::Rc;

use crate::core::BindingId;

pub(in crate::types) trait VariantOwners {
    fn variant_owner(&mut self, variant: BindingId) -> BindingId;
    fn variant_name(&mut self, variant: BindingId) -> Rc<str>;
}
