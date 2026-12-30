use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::ownership::text::enum_payloads::EnumPayloads;
use crate::ownership::text::text_view_node::TextViewNode;
use crate::types::{TextViews, Type, TypedExpr, TypedExprKind};

#[derive(Default)]
pub struct PayloadViews {
    arguments: FxHashMap<(BindingId, usize), usize>,
}

impl PayloadViews {
    pub fn plan(&mut self, expr: &TypedExpr, declared: EnumPayloads<'_>) {
        if let TypedExprKind::Variant(variant, payloads, order) = &expr.kind {
            let fields = (0..payloads.len()).map(|written| order.field_of(written));
            self.arguments.extend(fields.filter_map(|field| {
                let argument = declared.arguments(*variant, field).whole()?;
                Some(((*variant, field), argument))
            }));
        }
    }

    pub fn place(&self, expr: &mut TypedExpr, rows: &TextViews) -> Vec<TextViewNode> {
        let TypedExprKind::Variant(variant, payloads, order) = &mut expr.kind else {
            return Vec::new();
        };
        let Type::Named(_, held) = &expr.ty else {
            return Vec::new();
        };
        (payloads.iter_mut().enumerate())
            .filter_map(|(written, payload)| {
                let field = (*variant, order.field_of(written));
                let wanted = held.get(*self.arguments.get(&field)?)?;
                Self::view(payload, wanted, rows)
            })
            .collect()
    }

    fn view(payload: &mut TypedExpr, wanted: &Type, rows: &TextViews) -> Option<TextViewNode> {
        let row = rows
            .viewing(&payload.ty)
            .filter(|row| *row.view() == wanted.without_written_lifetimes())?;
        let node = TextViewNode::new(row);
        *payload = node.viewing(payload.clone());
        Some(node)
    }
}
