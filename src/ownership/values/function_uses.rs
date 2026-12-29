use rustc_hash::FxHashSet;

use super::function_parameter::FunctionParameter;
use super::function_receivers::{FunctionReceiver, FunctionReceivers};
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedAssignment, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedMatch,
};

pub(super) struct FunctionUses<'r> {
    receivers: &'r FunctionReceivers<'r>,
    names: FxHashSet<BindingId>,
    passed: FxHashSet<FunctionParameter>,
    may_be_stored: bool,
    escapes: bool,
}

impl<'r> FunctionUses<'r> {
    pub(super) fn of_local(
        local: BindingId,
        receivers: &'r FunctionReceivers<'r>,
        items: &[TypedBodyItem],
    ) -> Self {
        let mut uses = Self::new(local, receivers);
        uses.may_be_stored = true;
        uses.read(items);
        uses
    }

    pub(super) fn of_parameter(
        parameter: BindingId,
        receivers: &'r FunctionReceivers<'r>,
        items: &[TypedBodyItem],
    ) -> Self {
        let mut uses = Self::new(parameter, receivers);
        uses.read(items);
        uses
    }

    fn new(function: BindingId, receivers: &'r FunctionReceivers<'r>) -> Self {
        Self {
            receivers,
            names: FxHashSet::from_iter([function]),
            passed: FxHashSet::default(),
            may_be_stored: false,
            escapes: false,
        }
    }

    fn read(&mut self, items: &[TypedBodyItem]) {
        while self.finds_a_name(items) {}
    }

    pub(super) fn may_hold_a_function(ty: &Type) -> bool {
        matches!(ty.referent(), Type::Function(..) | Type::Generic(_))
    }

    pub(super) fn receiving_parameters(self) -> Option<FxHashSet<FunctionParameter>> {
        (!self.escapes).then_some(self.passed)
    }

    pub(super) fn stays_in(&self, kept: &FxHashSet<FunctionParameter>) -> bool {
        !self.escapes && self.passed.is_subset(kept)
    }

    fn finds_a_name(&mut self, items: &[TypedBodyItem]) -> bool {
        let known = self.names.len();
        self.items(items);
        self.names.len() > known
    }

    fn items(&mut self, items: &[TypedBodyItem]) {
        for item in items {
            match item {
                TypedBodyItem::Let(binder, value) if self.is_the_function(value) => {
                    self.names.insert(binder.binding);
                    self.inside(value);
                }
                TypedBodyItem::Let(_, value) | TypedBodyItem::Expr(value) => self.expr(value),
            }
        }
    }

    fn inside(&mut self, function: &TypedExpr) {
        if !matches!(function.kind, TypedExprKind::Leaf(_)) {
            self.expr(function);
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        if self.escapes {
            return;
        }
        match PassedCall::of(expr) {
            Some(call) => self.call(&call),
            None => self.uncalled(expr),
        }
        if let TypedExprKind::Assign(assignment) = &expr.kind {
            self.assignment(assignment);
        }
    }

    fn uncalled(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.names.contains(local) => {
                self.store();
            }
            TypedExprKind::Fn(lambda) => self.items(&lambda.body.items),
            TypedExprKind::Control(TypedControl::Block(TypedBlock { items })) => self.items(items),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Recur(arguments) => {
                self.escapes |= (arguments.iter()).any(|next| self.is_the_function(&next.value));
                self.children(expr);
            }
            _ => self.children(expr),
        }
    }

    fn store(&mut self) {
        self.escapes |= !self.may_be_stored;
    }

    fn children(&mut self, expr: &TypedExpr) {
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.escapes |= self.is_the_function(&matched.value);
        self.expr(&matched.value);
        for arm in &matched.arms {
            self.items(&arm.body.items);
        }
    }

    fn assignment(&mut self, assignment: &TypedAssignment) {
        let (place, value) = (&assignment.place().value, &assignment.value().value);
        if self.is_the_function(value) {
            self.names.extend(place.place_root());
        } else {
            self.escapes |= self.is_the_function(place) && value.function_value().is_none();
        }
    }

    fn call(&mut self, call: &PassedCall) {
        self.inside(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            if self.is_the_function(&argument.value) {
                self.pass(self.receivers.of_argument(call.callee, position));
                self.inside(&argument.value);
            } else {
                self.expr(&argument.value);
            }
        }
    }

    fn pass(&mut self, receiver: FunctionReceiver) {
        match receiver {
            FunctionReceiver::Parameter(parameter) => {
                self.passed.insert(parameter);
            }
            FunctionReceiver::Field(_) | FunctionReceiver::Template => self.store(),
            FunctionReceiver::Unknown => self.escapes = true,
        }
    }

    fn is_the_function(&self, value: &TypedExpr) -> bool {
        Self::may_hold_a_function(&value.ty)
            && !matches!(value.kind, TypedExprKind::Fn(_))
            && (self.names.iter()).any(|name| value.mentions_local(*name))
    }
}
