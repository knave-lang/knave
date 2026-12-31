use std::rc::Rc;

use crate::reader::Number;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Literal {
    Number(Number),
    String(#[serde(deserialize_with = "crate::shared_text::SharedText::decode")] Rc<str>),
    Bool(bool),
}
