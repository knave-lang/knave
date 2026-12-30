use std::rc::Rc;

use crate::ownership::text::text_view_node::TextViewNode;
use crate::types::{
    TextViews, Type, TypedBlock, TypedBodyItem, TypedControl, TypedDefinition, TypedExpr,
    TypedExprKind,
};

pub struct StoredViews<'v> {
    rows: &'v TextViews,
    placed: Vec<TextViewNode>,
}

impl<'v> StoredViews<'v> {
    pub fn new(rows: &'v TextViews) -> Self {
        Self {
            rows,
            placed: Vec::new(),
        }
    }

    pub fn place_in_locals(mut self, expr: &mut TypedExpr) -> Vec<TextViewNode> {
        match &mut expr.kind {
            TypedExprKind::Fn(lambda) => self.locals(&mut Rc::make_mut(lambda).body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.locals(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                (matched.arms.iter_mut()).for_each(|arm| self.locals(&mut arm.body));
            }
            _ => {}
        }
        self.placed
    }

    pub fn place_in_result(mut self, definition: &mut TypedDefinition) -> Vec<TextViewNode> {
        if let Some(result) = definition.value.ty.function_result().cloned()
            && let TypedExprKind::Fn(lambda) = &mut definition.value.kind
            && let Some(TypedBodyItem::Expr(given)) = Rc::make_mut(lambda).body.items.last_mut()
        {
            self.view(given, &result);
        }
        self.placed
    }

    fn locals(&mut self, block: &mut TypedBlock) {
        for item in &mut block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.view(value, &binder.ty);
            }
        }
    }

    fn view(&mut self, value: &mut TypedExpr, wanted: &Type) {
        if !matches!(wanted, Type::Named(..)) {
            return;
        }
        if let TypedExprKind::Control(control) = &mut value.kind {
            (control.tails_mut().into_iter()).for_each(|tail| self.view(tail, wanted));
            value.ty = wanted.clone();
        } else if let Some(row) = self.rows.viewing(&value.ty)
            && *row.view() == wanted.without_written_lifetimes()
        {
            let node = TextViewNode::new(row);
            *value = node.viewing(value.clone());
            self.placed.push(node);
        }
    }
}
