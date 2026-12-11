use std::rc::Rc;

use super::{RustTemplate, TypeExpr};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct TextView {
    pub lent: TypeExpr,
    pub view: TypeExpr,
    pub template: Rc<RustTemplate>,
}

impl TextView {
    pub fn printed(&self, mut type_expr: impl FnMut(&TypeExpr) -> String) -> String {
        let (lent, view) = (type_expr(&self.lent), type_expr(&self.view));
        format!("(text-view {lent} {view} {:?})", self.template.template)
    }
}
