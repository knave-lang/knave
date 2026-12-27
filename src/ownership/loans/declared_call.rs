use std::borrow::Cow;
use std::rc::Rc;

use crate::types::Type;

#[derive(Clone)]
pub struct DeclaredCall<'w> {
    pub function: Rc<Cow<'w, Type>>,
    pub position: usize,
    pub argument: &'w Type,
    pub result: &'w Type,
}
