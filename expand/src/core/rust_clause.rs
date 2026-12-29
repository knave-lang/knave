use std::rc::Rc;

use super::{ClausePassing, TypeExpr};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustClause {
    pub target: TypeExpr,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub template: Rc<str>,
    pub passing: ClausePassing,
}
