use std::rc::Rc;

use crate::source::Span;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct MacroOrigin {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub name: Rc<str>,
    pub defined: Span,
    pub call_site: Span,
    pub through_prelude: bool,
    pub in_project: bool,
}
