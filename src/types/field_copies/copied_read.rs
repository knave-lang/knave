use std::rc::Rc;

use crate::source::Span;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) struct CopiedRead {
    pub(in crate::types) span: Span,
    pub(in crate::types) field: Rc<str>,
    pub(in crate::types) owner: Type,
    pub(in crate::types) read: Type,
}
