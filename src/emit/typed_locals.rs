use rustc_hash::FxHashSet;

use super::let_annotation::LetAnnotation;
use super::slice_types::SliceTypes;
use crate::core::BindingId;
use crate::types::{
    Type, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedProgram,
};

pub(super) struct TypedLocals<'a> {
    annotation: LetAnnotation<'a>,
    types: SliceTypes<'a>,
    bindings: FxHashSet<BindingId>,
}

impl<'a> TypedLocals<'a> {
    pub(super) fn of(program: &'a TypedProgram, item: &TypedExpr) -> Self {
        let mut locals = Self {
            annotation: LetAnnotation::new(program),
            types: SliceTypes::new(program),
            bindings: FxHashSet::default(),
        };
        locals.find(item);
        locals
    }

    pub(super) fn include(&self, value: &TypedExpr) -> bool {
        matches!(&value.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.bindings.contains(binding))
    }

    fn find(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.lambda(lambda),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                for arm in &matched.arms {
                    self.block(&arm.body);
                }
            }
            _ => {}
        }
        for child in expr.children() {
            self.find(child);
        }
    }

    fn lambda(&mut self, lambda: &TypedLambda) {
        if lambda
            .params
            .iter()
            .all(|param| self.types.is_nameable(&param.ty))
        {
            self.add(lambda.params.iter());
        }
        self.block(&lambda.body);
    }

    fn block(&mut self, block: &TypedBlock) {
        let annotated: Vec<&TypedBinder> = block
            .items
            .iter()
            .filter_map(|item| match item {
                TypedBodyItem::Let(binder, _) => Some(binder),
                TypedBodyItem::Expr(_) => None,
            })
            .filter(|binder| self.annotation.is_emitted(binder))
            .collect();
        self.add(annotated.into_iter());
    }

    fn add<'b>(&mut self, binders: impl Iterator<Item = &'b TypedBinder>) {
        let named =
            binders.filter(|binder| matches!(binder.ty, Type::Primitive(_) | Type::Named(..)));
        self.bindings.extend(named.map(|binder| binder.binding));
    }
}
