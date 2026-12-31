use std::rc::Rc;

use super::text_position::TextPositions;
use super::text_view_node::TextViewNode;
use super::viewed_values::ViewedValues;
use crate::types::{TextViewRow, TextViews, Type, TypedBodyItem, TypedExpr, TypedExprKind};

pub struct BranchViews<'b, 'v> {
    viewed: &'b ViewedValues<'v>,
    rows: &'b TextViews,
    placed: Vec<TextViewNode>,
}

impl<'b, 'v> BranchViews<'b, 'v> {
    pub fn new(viewed: &'b ViewedValues<'v>, rows: &'b TextViews) -> Self {
        Self {
            viewed,
            rows,
            placed: Vec::new(),
        }
    }

    pub fn place(mut self, value: &mut TypedExpr) -> Vec<TextViewNode> {
        if matches!(value.kind, TypedExprKind::Control(_))
            && TextPositions::holds_text(&value.ty)
            && self.viewed.reads(value)
        {
            self.view_lent_tails(value);
        }
        self.placed
    }

    pub fn place_at_result(mut self, closure: &mut TypedExpr) -> Vec<TextViewNode> {
        let gives_a_view = (closure.ty.function_result())
            .is_some_and(|result| result.without_written_lifetimes() == Type::str_ref());
        if let TypedExprKind::Fn(lambda) = &mut closure.kind
            && gives_a_view
            && let Some(TypedBodyItem::Expr(result)) = Rc::make_mut(lambda).body.items.last_mut()
        {
            self.view_lent_tails(result);
        }
        self.placed
    }

    fn view_lent_tails(&mut self, value: &mut TypedExpr) {
        match &mut value.kind {
            TypedExprKind::Control(control) => {
                let placed = self.placed.len();
                for tail in control.tails_mut() {
                    self.view_lent_tails(tail);
                }
                let views = self.placed.len() > placed;
                if let Some(result) = control.results().first().filter(|_| views) {
                    value.ty = result.ty.clone();
                }
            }
            _ => self.view_lent(value),
        }
    }

    fn view_lent(&mut self, value: &mut TypedExpr) {
        if self.viewed.reads(value) {
            return;
        }
        let Some(row) = self.row_behind_references(&value.ty) else {
            return;
        };
        let node = TextViewNode::new(row);
        *value = node.viewing(value.clone());
        self.placed.push(node);
    }

    fn row_behind_references(&self, lent: &Type) -> Option<&'b TextViewRow> {
        match lent {
            Type::Ref(_, inner) if inner.is_reference() => self.row_behind_references(inner),
            _ => self.rows.viewing(lent),
        }
    }
}
