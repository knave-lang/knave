use std::rc::Rc;

use crate::source::Span;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BoundField {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub span: Span,
}
