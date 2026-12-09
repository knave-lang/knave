use std::rc::Rc;

use crate::source::Span;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BoundField {
    pub name: Rc<str>,
    pub span: Span,
}
