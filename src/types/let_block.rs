use super::typed::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
};

pub struct LetBlock<'e> {
    binder: &'e TypedBinder,
    bound: &'e TypedExpr,
}

impl<'e> LetBlock<'e> {
    pub fn of(expr: &'e TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => Self::in_block(block),
            _ => None,
        }
    }

    fn in_block(block: &'e TypedBlock) -> Option<Self> {
        let [
            TypedBodyItem::Let(binder, bound),
            TypedBodyItem::Expr(result),
        ] = block.items.as_slice()
        else {
            return None;
        };
        let TypedExprKind::Leaf(TypedLeaf::Local(result)) = &result.kind else {
            return None;
        };
        (*result == binder.binding).then_some(Self { binder, bound })
    }

    pub fn value(&self) -> &'e TypedExpr {
        self.nested().map_or(self.bound, |inner| inner.value())
    }

    pub fn holds_written_type(&self) -> bool {
        self.binder.annotated
            || self
                .nested()
                .is_some_and(|inner| inner.holds_written_type())
    }

    fn nested(&self) -> Option<Self> {
        Self::of(self.bound)
    }
}
