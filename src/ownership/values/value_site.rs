use std::rc::Rc;

use crate::core::BindingId;

#[derive(Clone)]
pub(super) enum ValueSite {
    Argument,
    Field(Rc<str>),
    Local(BindingId),
}
