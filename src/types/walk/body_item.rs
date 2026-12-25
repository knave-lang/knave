use crate::types::typed::{TypedBinder, TypedBodyItem, TypedExpr};

impl TypedBodyItem {
    pub fn as_let(&self) -> Option<(&TypedBinder, &TypedExpr)> {
        match self {
            TypedBodyItem::Let(binder, value) => Some((binder, value)),
            TypedBodyItem::Expr(_) => None,
        }
    }

    pub fn expr(&self) -> &TypedExpr {
        match self {
            TypedBodyItem::Let(_, value) | TypedBodyItem::Expr(value) => value,
        }
    }

    pub fn expr_mut(&mut self) -> &mut TypedExpr {
        match self {
            TypedBodyItem::Let(_, value) | TypedBodyItem::Expr(value) => value,
        }
    }

    pub fn binder(&self) -> Option<&TypedBinder> {
        match self {
            TypedBodyItem::Let(binder, _) => Some(binder),
            TypedBodyItem::Expr(_) => None,
        }
    }

    pub fn binder_mut(&mut self) -> Option<&mut TypedBinder> {
        match self {
            TypedBodyItem::Let(binder, _) => Some(binder),
            TypedBodyItem::Expr(_) => None,
        }
    }
}
