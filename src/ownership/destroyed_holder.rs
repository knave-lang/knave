use std::rc::Rc;

use crate::core::BindingId;

pub struct DestroyedHolder {
    pub owner: BindingId,
    pub depth: usize,
    pub label: Rc<str>,
}
