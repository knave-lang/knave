use super::text_view_node::TextViewNode;
use super::viewed_values::ViewedValues;
use crate::types::{TextViews, TypedExpr, TypedExprKind};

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
        if matches!(value.kind, TypedExprKind::Control(_)) && self.viewed.reads(value) {
            self.view_lent_tails(value);
        }
        self.placed
    }

    fn view_lent_tails(&mut self, value: &mut TypedExpr) {
        match &mut value.kind {
            TypedExprKind::Control(control) => {
                for tail in control.tails_mut() {
                    self.view_lent_tails(tail);
                }
            }
            _ => self.view_lent(value),
        }
    }

    fn view_lent(&mut self, value: &mut TypedExpr) {
        if self.viewed.reads(value) {
            return;
        }
        let Some(row) = self.rows.viewing(&value.ty) else {
            return;
        };
        let node = TextViewNode::new(row);
        let lent = match value.kind.clone() {
            TypedExprKind::Borrow(_, borrowed) => *borrowed,
            _ => value.clone(),
        };
        *value = node.viewing(lent);
        self.placed.push(node);
    }
}
