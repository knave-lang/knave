use crate::core::{TypeExpr, TypeExprKind};
use crate::types::Type;

pub struct LentView<'t> {
    view: &'t TypeExpr,
}

impl<'t> LentView<'t> {
    pub fn new(view: &'t TypeExpr) -> Self {
        Self { view }
    }

    pub fn is_taken_by(&self, parameter: &Type) -> bool {
        let (Type::Ref(_, borrowed), TypeExprKind::Reference(_, _, viewed)) =
            (parameter, self.view.kind())
        else {
            return false;
        };
        match (&**borrowed, viewed.kind()) {
            (Type::Primitive(borrowed), TypeExprKind::Primitive(viewed)) => borrowed == viewed,
            (Type::Named(borrowed, _), TypeExprKind::Named(viewed, _)) => borrowed == viewed,
            _ => false,
        }
    }
}
