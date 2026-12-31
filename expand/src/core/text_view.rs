use std::rc::Rc;

use super::{RustTemplate, TypeExpr, TypeExprKind};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub struct TextView {
    pub template: Rc<RustTemplate>,
}

impl TextView {
    pub fn lent(&self) -> &TypeExpr {
        self.signature().0
    }

    pub fn printed(&self, mut type_expr: impl FnMut(&TypeExpr) -> String) -> String {
        let (lent, view) = self.signature();
        let (lent, view) = (type_expr(&self.bound(lent)), type_expr(view));
        format!("(text-view {lent} {view} {:?})", self.template.template)
    }

    fn bound(&self, lent: &TypeExpr) -> TypeExpr {
        match self.template.type_expr.kind() {
            TypeExprKind::Where(binders, _) => TypeExpr::new(
                TypeExprKind::Where(binders.clone(), Box::new(lent.clone())),
                lent.span(),
            ),
            _ => lent.clone(),
        }
    }

    fn signature(&self) -> (&TypeExpr, &TypeExpr) {
        let scheme = self.template.type_expr.where_body();
        let TypeExprKind::Function(_, parameters, view) = scheme.kind() else {
            unreachable!("a text view's template holds its `(fn (lent) view)` scheme")
        };
        (&parameters[0], view)
    }
}
