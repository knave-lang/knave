use std::rc::Rc;

use super::calls::call_expressions::CallExpressions;
use super::layers::coerced_layers::CoercedLayers;
use super::layers::pointed_type::PointedType;
use super::retype_expression::RetypeExpression;
use super::retyped_bindings::RetypedBindings;
use super::retyping_scope::RetypingScope;
use super::values::assignment_retyping::AssignmentRetyping;
use super::values::closure_type::ClosureType;
use super::values::construction_retyping::ConstructionRetyping;
use super::values::field_read_type::FieldReadType;
use super::values::pattern_retyping::PatternRetyping;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_program::site::Site;
use crate::ownership::text::text_types::TextTypes;
use crate::types::{
    Type, TypedBlock, TypedBodyItem, TypedControl, TypedDefinition, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedStructExpr,
};

pub struct ExpressionRetyping<'r, 'g> {
    scope: RetypingScope<'r, 'g>,
    bindings: RetypedBindings<'r, 'g>,
}

impl RetypeExpression for ExpressionRetyping<'_, '_> {
    fn retype(&self, expr: &mut TypedExpr) {
        self.expr(expr);
    }
}

impl<'r, 'g> ExpressionRetyping<'r, 'g> {
    pub fn new(scope: RetypingScope<'r, 'g>, bindings: RetypedBindings<'r, 'g>) -> Self {
        Self { scope, bindings }
    }

    pub fn definition(&self, definition: &mut TypedDefinition) {
        let decided = self.scope.signatures.of_definition(definition.binding);
        match &mut definition.value.kind {
            TypedExprKind::Fn(lambda) => {
                self.lambda(Rc::make_mut(lambda));
                if let Some(signature) = decided {
                    definition.scheme.body = signature.decided.clone();
                    definition.value.ty = signature.decided.clone();
                }
            }
            _ => {
                self.expr(&mut definition.value);
                if let Some(signature) = decided.filter(|signature| signature.is_settled()) {
                    definition.scheme.body = signature.decided.clone();
                    definition.value.ty = signature.decided.clone();
                }
            }
        }
    }

    fn lambda(&self, lambda: &mut TypedLambda) {
        self.bindings.enter(lambda);
        self.block(&mut lambda.body);
        self.bindings.leave();
        Self::settle_wrapped_type(lambda);
    }

    fn settle_wrapped_type(lambda: &mut TypedLambda) {
        let settled = lambda.wrapped_call().map(|(callee, _)| callee.ty.clone());
        if let (Some(wrapped), Some(settled)) = (&mut lambda.wraps, settled) {
            wrapped.ty = settled;
        }
    }

    fn block(&self, block: &mut TypedBlock) {
        for item in &mut block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.expr(value);
                    self.bindings.give([(binder.binding, value.ty.clone())]);
                    self.bindings.retype(binder);
                }
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn expr(&self, expr: &mut TypedExpr) {
        match &mut expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, &mut expr.ty),
            TypedExprKind::Fn(lambda) => {
                self.lambda(Rc::make_mut(lambda));
                let site = self.scope.sites.site(expr);
                ClosureType::new(self.scope.slots, site).settle(expr);
            }
            TypedExprKind::Call(..) => {
                let site = self.scope.sites.site(expr);
                CallExpressions::new(&self.scope, &self.bindings, self).retype(expr, site);
            }
            TypedExprKind::Recur(arguments) => {
                CallExpressions::new(&self.scope, &self.bindings, self).recur(arguments);
            }
            TypedExprKind::Control(control) => self.control(control, &mut expr.ty),
            TypedExprKind::Assign(assignment) => {
                (assignment.arguments.iter_mut())
                    .for_each(|argument| self.expr(&mut argument.value));
                AssignmentRetyping::new(TextTypes::new(self.scope.program))
                    .view_queries(assignment);
            }
            _ => self.held(expr),
        }
    }

    fn held(&self, expr: &mut TypedExpr) {
        let site = self.scope.sites.site(expr);
        match &mut expr.kind {
            TypedExprKind::Borrow(_, value) => {
                let written = value.ty.clone();
                self.expr(value);
                expr.ty = PointedType::around(&expr.ty, &written, &value.ty);
            }
            TypedExprKind::Deref(value) => self.pointed(value, &mut expr.ty),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let read = FieldReadType::new(self.scope.program, self.scope.slots, label);
                let checked = read.field(&owner.ty);
                self.expr(owner);
                expr.ty = read.decided((checked, &owner.ty), &expr.ty);
            }
            TypedExprKind::Struct(TypedStructExpr::New(structure, fields)) => {
                (fields.iter_mut()).for_each(|(_, value)| self.expr(value));
                expr.ty = self
                    .constructed(site, &expr.ty)
                    .structure(*structure, fields);
            }
            TypedExprKind::Variant(variant, payloads, order) => {
                payloads.iter_mut().for_each(|value| self.expr(value));
                let held = (payloads.iter().enumerate())
                    .map(|(written, value)| (order.field_of(written), value.ty.clone()));
                expr.ty = self.constructed(site, &expr.ty).variant(*variant, held);
            }
            _ => (expr.children_mut().into_iter()).for_each(|child| self.expr(child)),
        }
    }

    fn pointed(&self, value: &mut TypedExpr, ty: &mut Type) {
        let dropped = CoercedLayers::between(PointedType::behind(&value.ty).as_ref(), ty);
        self.expr(value);
        if let Some(held) = PointedType::behind(&value.ty) {
            *ty = dropped.off(&held);
        }
    }

    fn leaf(&self, leaf: &TypedLeaf, ty: &mut Type) {
        match leaf {
            TypedLeaf::Local(binding) => {
                *ty = self.bindings.read(*binding, ty);
            }
            TypedLeaf::Global(binding, _) if ty.function_result().is_none() => {
                *ty = self.scope.slots.decided(&SlotOwner::Global(*binding), ty);
            }
            _ => {}
        }
    }

    fn control(&self, control: &mut TypedControl, ty: &mut Type) {
        let dropped = CoercedLayers::of_control(control, ty);
        match control {
            TypedControl::Block(block) => self.block(block),
            TypedControl::If(test, then, otherwise) => {
                [test, then, otherwise]
                    .into_iter()
                    .for_each(|part| self.expr(part));
            }
            TypedControl::Match(matched) => {
                self.expr(&mut matched.value);
                for arm in &mut matched.arms {
                    for binder in arm.pattern.binders_mut() {
                        self.bindings.retype(binder);
                    }
                    let types = TextTypes::new(self.scope.program);
                    let bound =
                        PatternRetyping::new(types).retype(&mut arm.pattern, &matched.value.ty);
                    self.bindings.give_matched(bound);
                    self.block(&mut arm.body);
                }
            }
        }
        if let Some(result) = control.results().first() {
            *ty = dropped.off(&result.ty);
        }
    }

    fn constructed(&self, site: Site, checked: &Type) -> ConstructionRetyping<'_> {
        let decided = self.scope.slots.decided(&SlotOwner::Value(site), checked);
        ConstructionRetyping::new(TextTypes::new(self.scope.program), decided)
    }
}
