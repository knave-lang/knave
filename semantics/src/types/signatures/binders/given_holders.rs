use std::rc::Rc;

use crate::core::BindingId;

pub(in crate::types) struct GivenHolders {
    pub(in crate::types) receiver: Option<BindingId>,
    pub(in crate::types) impl_variables: Vec<Rc<str>>,
}
