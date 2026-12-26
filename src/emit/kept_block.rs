use rustc_hash::FxHashSet;

use super::lifted_temporary::LiftedTemporary;
use super::lifted_value::LiftedValue;
use crate::core::BindingId;
use crate::types::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
};

pub struct KeptBlock {
    lent: FxHashSet<BindingId>,
    declarations: Vec<LiftedTemporary>,
    items: Vec<TypedBodyItem>,
}

impl KeptBlock {
    pub fn new(lent: FxHashSet<BindingId>) -> Self {
        Self {
            lent,
            declarations: Vec::new(),
            items: Vec::new(),
        }
    }

    pub fn keep(&mut self, item: &TypedBodyItem, local: Option<LiftedValue<'_, TypedExpr>>) {
        match (item, local) {
            (TypedBodyItem::Let(binder, _), Some(local)) => self.keep_local(binder, local),
            _ => self.items.push(item.clone()),
        }
    }

    fn keep_local(&mut self, binder: &TypedBinder, local: LiftedValue<'_, TypedExpr>) {
        let (temporaries, value) = local.into_parts();
        for temporary in temporaries {
            let (declaration, assignment) = temporary.declared_apart();
            self.declarations.push(declaration);
            self.items.extend(assignment.map(TypedBodyItem::Expr));
        }
        if self.lent.contains(&binder.binding) {
            self.declare(binder, value);
        } else {
            self.items.push(TypedBodyItem::Let(binder.clone(), value));
        }
    }

    fn declare(&mut self, binder: &TypedBinder, value: TypedExpr) {
        let written = binder.with_written_type(&value);
        let (declaration, assignment) = LiftedTemporary::declared_local(written, value);
        self.declarations.push(declaration);
        self.items.push(TypedBodyItem::Expr(assignment));
    }

    pub fn into_parts(self, block: &TypedExpr) -> (Vec<LiftedTemporary>, TypedExpr) {
        let items = self.items;
        let kept = TypedExpr {
            kind: TypedExprKind::Control(TypedControl::Block(TypedBlock { items })),
            ty: block.ty.clone(),
            span: block.span,
        };
        (self.declarations, kept)
    }
}
