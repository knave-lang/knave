use std::rc::Rc;

use super::Type;
use super::parameterized::Parameterized;
use super::passing::PassedCall;
use super::typed::{
    LetValue, TypedArgument, TypedArm, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedStructExpr,
};
use crate::core::BindingId;

impl TypedExpr {
    pub fn let_block_value(&self) -> Option<&TypedExpr> {
        self.let_block().map(|(_, value)| value)
    }

    pub fn holds_written_type(&self) -> bool {
        self.let_block().is_some_and(|(binder, _)| binder.annotated)
    }

    fn let_block(&self) -> Option<(&TypedBinder, &TypedExpr)> {
        let TypedExprKind::Control(TypedControl::Block(block)) = &self.kind else {
            return None;
        };
        let [
            TypedBodyItem::Let(binder, inner),
            TypedBodyItem::Expr(result),
        ] = block.items.as_slice()
        else {
            return None;
        };
        let TypedExprKind::Leaf(TypedLeaf::Local(result)) = &result.kind else {
            return None;
        };
        (*result == binder.binding).then(|| inner.let_block().unwrap_or((binder, inner)))
    }

    pub fn lambda_value(&self) -> Option<&TypedLambda> {
        match &self.let_block_value().unwrap_or(self).kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }

    pub fn let_bindings(&self) -> LetBindings<'_> {
        LetBindings {
            pending: vec![LetWalkStep::Visit(self)],
        }
    }

    pub fn repeats(&self) -> bool {
        match &self.kind {
            TypedExprKind::Recur(_) => true,
            TypedExprKind::Fn(_) => false,
            _ => self.children().into_iter().any(Self::repeats),
        }
    }

    pub fn children(&self) -> Vec<&TypedExpr> {
        match &self.kind {
            TypedExprKind::Leaf(_) => Vec::new(),
            TypedExprKind::Fn(lambda) => lambda.body.expressions().collect(),
            TypedExprKind::Control(control) => control.children(),
            other => match PassedCall::of(self) {
                Some(PassedCall { callee, arguments }) => std::iter::once(callee)
                    .chain(arguments.iter().map(|argument| &argument.value))
                    .collect(),
                None => other.nested_children(),
            },
        }
    }

    pub fn children_mut(&mut self) -> Vec<&mut TypedExpr> {
        match &mut self.kind {
            TypedExprKind::Leaf(_) => Vec::new(),
            TypedExprKind::Fn(lambda) => Rc::make_mut(lambda).body.expressions_mut().collect(),
            TypedExprKind::Call(callee, arguments) => std::iter::once(callee.as_mut())
                .chain(arguments.iter_mut().map(|argument| &mut argument.value))
                .collect(),
            TypedExprKind::Control(control) => control.children_mut(),
            other => other.nested_children_mut(),
        }
    }

    pub fn visit_children_mut(&mut self, visit: &mut impl FnMut(Option<LetValue>, &mut TypedExpr)) {
        match &mut self.kind {
            TypedExprKind::Fn(lambda) => Rc::make_mut(lambda).body.visit_items_mut(visit),
            TypedExprKind::Control(TypedControl::Block(block)) => block.visit_items_mut(visit),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                visit(None, &mut matched.value);
                for arm in &mut matched.arms {
                    arm.body.visit_items_mut(visit);
                }
            }
            _ => {
                for child in self.children_mut() {
                    visit(None, child);
                }
            }
        }
    }

    pub fn binders(&self) -> Vec<&TypedBinder> {
        match &self.kind {
            TypedExprKind::Fn(lambda) => lambda.binders().collect(),
            TypedExprKind::Control(TypedControl::Block(block)) => block.binders().collect(),
            TypedExprKind::Control(TypedControl::Match(matched)) => matched
                .arms
                .iter()
                .flat_map(|arm| arm.pattern.binders().into_iter().chain(arm.body.binders()))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn binders_mut(&mut self) -> Vec<&mut TypedBinder> {
        match &mut self.kind {
            TypedExprKind::Fn(lambda) => Rc::make_mut(lambda).binders_mut(),
            TypedExprKind::Control(TypedControl::Block(block)) => block.binders_mut().collect(),
            TypedExprKind::Control(TypedControl::Match(matched)) => matched
                .arms
                .iter_mut()
                .flat_map(|arm| {
                    arm.pattern
                        .binders_mut()
                        .into_iter()
                        .chain(arm.body.binders_mut())
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

pub struct LetBindings<'e> {
    pending: Vec<LetWalkStep<'e>>,
}

enum LetWalkStep<'e> {
    Visit(&'e TypedExpr),
    Yield(&'e TypedBinder, &'e TypedExpr),
}

impl<'e> Iterator for LetBindings<'e> {
    type Item = (&'e TypedBinder, &'e TypedExpr);

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(step) = self.pending.pop() {
            match step {
                LetWalkStep::Yield(binder, value) => return Some((binder, value)),
                LetWalkStep::Visit(expr) => self.visit(expr),
            }
        }
        None
    }
}

impl<'e> LetBindings<'e> {
    fn visit(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.visit_block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.visit_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                matched
                    .arms
                    .iter()
                    .rev()
                    .for_each(|arm| self.visit_block(&arm.body));
                self.pending.push(LetWalkStep::Visit(&matched.value));
            }
            _ => self
                .pending
                .extend(expr.children().into_iter().rev().map(LetWalkStep::Visit)),
        }
    }

    fn visit_block(&mut self, block: &'e TypedBlock) {
        for item in block.items.iter().rev() {
            self.pending.push(LetWalkStep::Visit(item.expr()));
            if let TypedBodyItem::Let(binder, value) = item {
                self.pending.push(LetWalkStep::Yield(binder, value));
            }
        }
    }
}

impl TypedExprKind {
    pub fn is_dereference(&self) -> bool {
        matches!(self, TypedExprKind::Deref(_))
    }

    fn nested_children(&self) -> Vec<&TypedExpr> {
        match self {
            TypedExprKind::Recur(arguments) => {
                arguments.iter().map(|argument| &argument.value).collect()
            }
            TypedExprKind::Try { value, .. }
            | TypedExprKind::Borrow(_, value)
            | TypedExprKind::Deref(value)
            | TypedExprKind::TraitObject(value, _) => vec![value],
            TypedExprKind::Struct(structure) => structure.children(),
            TypedExprKind::Variant(_, arguments, _) => arguments.iter().collect(),
            TypedExprKind::Assoc(value, keys, item) => std::iter::once(value.as_ref())
                .chain(keys)
                .chain(std::iter::once(item.as_ref()))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn nested_children_mut(&mut self) -> Vec<&mut TypedExpr> {
        match self {
            TypedExprKind::Recur(arguments) => arguments
                .iter_mut()
                .map(|argument| &mut argument.value)
                .collect(),
            TypedExprKind::Try { value, .. }
            | TypedExprKind::Borrow(_, value)
            | TypedExprKind::Deref(value)
            | TypedExprKind::TraitObject(value, _) => vec![value],
            TypedExprKind::Struct(structure) => structure.children_mut(),
            TypedExprKind::Variant(_, arguments, _) => arguments.iter_mut().collect(),
            TypedExprKind::Assoc(value, keys, item) => std::iter::once(value.as_mut())
                .chain(keys.iter_mut())
                .chain(std::iter::once(item.as_mut()))
                .collect(),
            TypedExprKind::Assign(assignment) => std::iter::once(&mut assignment.template)
                .chain(
                    assignment
                        .arguments
                        .iter_mut()
                        .map(|argument| &mut argument.value),
                )
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl TypedControl {
    pub fn tails(&self) -> Vec<&TypedExpr> {
        match self {
            TypedControl::Block(block) => block.tail().into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then, otherwise],
            TypedControl::Match(matched) => (matched.arms.iter())
                .filter_map(|arm| arm.body.tail())
                .collect(),
        }
    }

    pub fn tails_mut(&mut self) -> Vec<&mut TypedExpr> {
        match self {
            TypedControl::Block(block) => block.tail_mut().into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then.as_mut(), otherwise.as_mut()],
            TypedControl::Match(matched) => (matched.arms.iter_mut())
                .filter_map(|arm| arm.body.tail_mut())
                .collect(),
        }
    }

    fn children(&self) -> Vec<&TypedExpr> {
        match self {
            TypedControl::Block(block) => block.expressions().collect(),
            TypedControl::If(test, then, otherwise) => vec![test, then, otherwise],
            TypedControl::Match(matched) => std::iter::once(matched.value.as_ref())
                .chain(matched.arms.iter().flat_map(|arm| arm.body.expressions()))
                .collect(),
        }
    }

    fn children_mut(&mut self) -> Vec<&mut TypedExpr> {
        match self {
            TypedControl::Block(block) => block.expressions_mut().collect(),
            TypedControl::If(test, then, otherwise) => {
                vec![test.as_mut(), then.as_mut(), otherwise.as_mut()]
            }
            TypedControl::Match(matched) => std::iter::once(matched.value.as_mut())
                .chain(
                    matched
                        .arms
                        .iter_mut()
                        .flat_map(|arm| arm.body.expressions_mut()),
                )
                .collect(),
        }
    }
}

impl TypedStructExpr {
    pub fn children(&self) -> Vec<&TypedExpr> {
        match self {
            TypedStructExpr::New(_, fields) => fields.iter().map(|(_, value)| value).collect(),
            TypedStructExpr::Update(_, base, fields) => std::iter::once(base.as_ref())
                .chain(fields.iter().map(|(_, value)| value))
                .collect(),
            TypedStructExpr::Field(value, _) => vec![value],
        }
    }

    fn children_mut(&mut self) -> Vec<&mut TypedExpr> {
        match self {
            TypedStructExpr::New(_, fields) => fields.iter_mut().map(|(_, value)| value).collect(),
            TypedStructExpr::Update(_, base, fields) => std::iter::once(base.as_mut())
                .chain(fields.iter_mut().map(|(_, value)| value))
                .collect(),
            TypedStructExpr::Field(value, _) => vec![value.as_mut()],
        }
    }
}

impl TypedLambda {
    pub fn inlinable_literal(expr: &TypedExpr) -> Option<&TypedLambda> {
        match &expr.kind {
            TypedExprKind::Fn(lambda) if !lambda.body.contains_try() => Some(lambda),
            _ => None,
        }
    }

    pub fn returns_closure(&self) -> bool {
        self.body
            .tail()
            .is_some_and(|tail| matches!(tail.ty, Type::Function(..)))
    }

    pub fn wrapped_call(&self) -> Option<(&TypedExpr, &[TypedArgument])> {
        self.wraps.as_ref()?;
        match self.body.items.as_slice() {
            [
                TypedBodyItem::Expr(TypedExpr {
                    kind: TypedExprKind::Call(callee, arguments),
                    ..
                }),
            ] => Some((callee, arguments)),
            _ => None,
        }
    }

    pub fn wrapped_arguments_mut(&mut self) -> Option<&mut [TypedArgument]> {
        self.wraps.as_ref()?;
        match self.body.items.as_mut_slice() {
            [
                TypedBodyItem::Expr(TypedExpr {
                    kind: TypedExprKind::Call(_, arguments),
                    ..
                }),
            ] => Some(arguments),
            _ => None,
        }
    }

    pub fn binders(&self) -> impl Iterator<Item = &TypedBinder> {
        self.params.iter().chain(self.body.binders())
    }

    fn binders_mut(&mut self) -> Vec<&mut TypedBinder> {
        self.params
            .iter_mut()
            .chain(self.body.binders_mut())
            .collect()
    }
}

impl TypedMatch {
    pub fn reachable_arms(&self) -> impl Iterator<Item = &TypedArm> {
        let unreachable = &self.coverage.unreachable_positions;
        let arms = self.arms.iter().enumerate();
        arms.filter_map(|(position, arm)| (!unreachable.contains(&position)).then_some(arm))
    }
}

impl TypedControl {
    pub fn reachable_results(&self) -> Vec<&TypedExpr> {
        match self {
            TypedControl::Match(matched) => {
                let arms = matched.reachable_arms();
                arms.filter_map(|arm| arm.body.tail()).collect()
            }
            _ => self.results(),
        }
    }

    pub fn results(&self) -> Vec<&TypedExpr> {
        match self {
            TypedControl::Block(block) => block.tail().into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then, otherwise],
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .filter_map(|arm| arm.body.tail())
                .collect(),
        }
    }
}

impl TypedBlock {
    pub fn let_bindings(&self) -> LetBindings<'_> {
        let mut bindings = LetBindings {
            pending: Vec::new(),
        };
        bindings.visit_block(self);
        bindings
    }

    pub fn contains_try(&self) -> bool {
        self.expressions().any(Self::expression_contains_try)
    }

    fn expression_contains_try(expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Try { .. } => true,
            TypedExprKind::Fn(_) => false,
            _ => expr
                .children()
                .into_iter()
                .any(Self::expression_contains_try),
        }
    }

    pub fn expressions(&self) -> impl Iterator<Item = &TypedExpr> {
        self.items.iter().map(TypedBodyItem::expr)
    }

    pub fn repeats(&self) -> bool {
        self.expressions().any(TypedExpr::repeats)
    }

    pub fn tail(&self) -> Option<&TypedExpr> {
        match self.items.last() {
            Some(TypedBodyItem::Expr(tail)) => Some(tail),
            _ => None,
        }
    }

    pub fn tail_mut(&mut self) -> Option<&mut TypedExpr> {
        match self.items.last_mut() {
            Some(TypedBodyItem::Expr(tail)) => Some(tail),
            _ => None,
        }
    }

    pub fn expressions_mut(&mut self) -> impl Iterator<Item = &mut TypedExpr> {
        self.items.iter_mut().map(TypedBodyItem::expr_mut)
    }

    fn visit_items_mut(&mut self, visit: &mut impl FnMut(Option<LetValue>, &mut TypedExpr)) {
        for item in &mut self.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    let let_value = LetValue {
                        binder_span: binder.span,
                        annotated: binder.annotated,
                    };
                    visit(Some(let_value), value);
                }
                TypedBodyItem::Expr(value) => visit(None, value),
            }
        }
    }

    fn binders(&self) -> impl Iterator<Item = &TypedBinder> {
        self.items.iter().filter_map(TypedBodyItem::binder)
    }

    fn binders_mut(&mut self) -> impl Iterator<Item = &mut TypedBinder> {
        self.items.iter_mut().filter_map(TypedBodyItem::binder_mut)
    }
}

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

    fn binder(&self) -> Option<&TypedBinder> {
        match self {
            TypedBodyItem::Let(binder, _) => Some(binder),
            TypedBodyItem::Expr(_) => None,
        }
    }

    fn binder_mut(&mut self) -> Option<&mut TypedBinder> {
        match self {
            TypedBodyItem::Let(binder, _) => Some(binder),
            TypedBodyItem::Expr(_) => None,
        }
    }
}

impl Parameterized for TypedLambda {
    fn parameter_bindings(&self) -> impl Iterator<Item = BindingId> + Clone + '_ {
        self.params.iter().map(|param| param.binding)
    }
}
