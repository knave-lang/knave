use std::borrow::Cow;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::local_mentions::LocalMentions;
use super::propagated_errors::PropagatedErrors;
use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::ownership::definitions::LocalDefinitions;
use crate::types::{
    Borrow, ChangedArgument, Parameterized, PassedCall, Pipelines, Type, TypedArgument, TypedBlock,
    TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
};

#[derive(Clone, Copy)]
enum FunctionReach {
    ThroughItsResult,
    ThroughItsCaptures,
}

#[derive(Clone)]
pub(super) struct CaptureReach<'r> {
    rules: &'r dyn RegionRules,
    aliases: &'r LetAliases<'r>,
    functions: FunctionReach,
    owned: Rc<FxHashSet<BindingId>>,
    holders: FxHashSet<BindingId>,
}

impl<'r> CaptureReach<'r> {
    pub(super) fn of(
        rules: &'r dyn RegionRules,
        aliases: &'r LetAliases<'r>,
        closure: &TypedLambda,
    ) -> Self {
        let reach = Self {
            rules,
            aliases,
            functions: FunctionReach::ThroughItsResult,
            owned: LocalDefinitions::default().of(closure),
            holders: FxHashSet::default(),
        };
        CaptureHolders::new(reach).found_in(closure)
    }

    pub(super) fn tracing_parameter(&self, closure: &TypedLambda, parameter: BindingId) -> Self {
        let mut owned = FxHashSet::clone(&self.owned);
        owned.remove(&parameter);
        let reach = Self {
            functions: FunctionReach::ThroughItsCaptures,
            owned: Rc::new(owned),
            holders: FxHashSet::default(),
            ..self.clone()
        };
        CaptureHolders::new(reach).found_in(closure)
    }

    pub(super) fn result_may_borrow_a_capture(&self, closure: &TypedLambda) -> bool {
        self.block_lends(&closure.body)
            || (PropagatedErrors::new(self.rules).borrowing_values_tried_in(closure))
                .into_iter()
                .any(|tried| self.lends(tried))
    }

    pub(super) fn captures_nothing(&self, closure: &TypedLambda) -> bool {
        let captures = LocalMentions::of(|binding| self.is_captured(binding));
        !(closure.body.expressions()).any(|expr| captures.appear_in(expr))
    }

    pub(super) fn is_captured(&self, binding: BindingId) -> bool {
        !self.owned.contains(&binding)
    }

    pub(super) fn holds_a_capture(&self, binding: BindingId) -> bool {
        self.is_captured(binding) || self.holders.contains(&binding)
    }

    pub(super) fn rules(&self) -> &'r dyn RegionRules {
        self.rules
    }

    fn lends(&self, value: &TypedExpr) -> bool {
        if matches!(value.ty, Type::Function(..)) {
            return self.function_value_lends(value);
        }
        self.rules.carries_borrow(&value.ty) && self.reaching_into(&value.ty).borrow_lends(value)
    }

    fn function_value_lends(&self, function: &TypedExpr) -> bool {
        match self.functions {
            FunctionReach::ThroughItsResult => self.function_lends(function),
            FunctionReach::ThroughItsCaptures => {
                LocalMentions::of(|binding| self.holds_a_capture(binding)).appear_in(function)
            }
        }
    }

    fn reaching_into(&self, ty: &Type) -> Cow<'_, Self> {
        let pipelines = Pipelines::new(self.rules.program().declarations.types().rust_types());
        if pipelines.may_hold_a_closure(ty) {
            Cow::Borrowed(self)
        } else {
            Cow::Owned(Self {
                functions: FunctionReach::ThroughItsResult,
                ..self.clone()
            })
        }
    }

    fn borrow_lends(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Borrow(_, place) => self.place_lends(place),
            TypedExprKind::Control(control) => self.control_lends(control),
            _ if value.place_root().is_some() => self.root_lends(value),
            _ => match PassedCall::of(value) {
                Some(call) => self.call_lends(&call),
                None => (value.children().into_iter()).any(|child| self.lends(child)),
            },
        }
    }

    fn place_lends(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Deref(reference) => self.place_lends(reference),
            _ => self.root_lends(place) || self.lends(place),
        }
    }

    fn root_lends(&self, place: &TypedExpr) -> bool {
        place
            .place_root()
            .is_some_and(|root| self.holds_a_capture(root))
    }

    fn control_lends(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.block_lends(block),
            TypedControl::If(_, then, otherwise) => self.lends(then) || self.lends(otherwise),
            TypedControl::Match(matched) => {
                matched.arms.iter().any(|arm| self.block_lends(&arm.body))
            }
        }
    }

    fn block_lends(&self, block: &TypedBlock) -> bool {
        block.tail().is_some_and(|tail| self.lends(tail))
    }

    fn call_lends(&self, call: &PassedCall) -> bool {
        let takes_a_callback =
            (call.arguments.iter()).any(|argument| matches!(argument.value.ty, Type::Function(..)));
        self.function_lends(call.callee)
            || call
                .arguments
                .iter()
                .enumerate()
                .filter(|(position, _)| {
                    takes_a_callback || self.result_may_borrow(call.callee, *position)
                })
                .any(|(_, argument)| self.argument_lends(argument))
    }

    fn function_lends(&self, function: &TypedExpr) -> bool {
        match &function.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => self.local_function_lends(function),
            TypedExprKind::Leaf(_) => false,
            TypedExprKind::Fn(inlined) => self.result_may_borrow_a_capture(inlined),
            _ => true,
        }
    }

    fn local_function_lends(&self, function: &TypedExpr) -> bool {
        if !self.root_lends(function) {
            return false;
        }
        match &self.aliases.resolve(function).kind {
            TypedExprKind::Fn(closure) => {
                Self::of(self.rules, self.aliases, closure).result_may_borrow_a_capture(closure)
            }
            _ => true,
        }
    }

    fn result_may_borrow(&self, callee: &TypedExpr, position: usize) -> bool {
        self.rules
            .program()
            .template_borrows
            .read_template(callee, true, |_, ties| {
                ties.is_none_or(|ties| ties.tie_at(position).is_some())
            })
    }

    fn argument_lends(&self, argument: &TypedArgument) -> bool {
        match argument.borrow {
            Borrow::None => self.lends(&argument.value),
            _ => self.place_lends(&argument.value),
        }
    }
}

struct CaptureHolders<'r> {
    reach: CaptureReach<'r>,
    recurring: Vec<BindingId>,
}

impl<'r> CaptureHolders<'r> {
    fn new(reach: CaptureReach<'r>) -> Self {
        Self {
            reach,
            recurring: Vec::new(),
        }
    }

    fn found_in(mut self, closure: &TypedLambda) -> CaptureReach<'r> {
        while self.finds_more(closure) {}
        self.reach
    }

    fn finds_more(&mut self, closure: &TypedLambda) -> bool {
        let known = self.reach.holders.len();
        self.function(closure);
        self.reach.holders.len() > known
    }

    fn function(&mut self, function: &TypedLambda) {
        let recurring = function.parameter_bindings().collect();
        let enclosing = std::mem::replace(&mut self.recurring, recurring);
        self.block(&function.body);
        self.recurring = enclosing;
    }

    fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.expr(value);
                    if self.reach.lends(value) {
                        self.reach.holders.insert(binder.binding);
                    }
                }
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.function(lambda),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Recur(arguments) => self.recur(arguments),
            _ => self.children(expr),
        }
    }

    fn children(&mut self, expr: &TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            self.bind_called_parameters(&call);
            self.bind_callback_parameters(call.arguments);
            self.store_in_changed_arguments(call.arguments);
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        if self.reach.place_lends(&matched.value) {
            let binders = matched.arms.iter().flat_map(|arm| arm.pattern.binders());
            self.reach
                .holders
                .extend(binders.map(|binder| binder.binding));
        }
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn recur(&mut self, arguments: &[TypedArgument]) {
        for (parameter, argument) in self.recurring.iter().zip(arguments) {
            if self.reach.argument_lends(argument) {
                self.reach.holders.insert(*parameter);
            }
        }
    }

    fn bind_called_parameters(&mut self, call: &PassedCall) {
        let TypedExprKind::Fn(called) = &self.reach.aliases.resolve(call.callee).kind else {
            return;
        };
        for (parameter, argument) in called.params.iter().zip(call.arguments) {
            if self.reach.argument_lends(argument) {
                self.reach.holders.insert(parameter.binding);
            }
        }
    }

    fn bind_callback_parameters(&mut self, arguments: &[TypedArgument]) {
        if !arguments
            .iter()
            .any(|argument| self.reach.argument_lends(argument))
        {
            return;
        }
        for argument in arguments {
            if let TypedExprKind::Fn(callback) = &self.reach.aliases.resolve(&argument.value).kind {
                let parameters = callback.params.iter().map(|parameter| parameter.binding);
                self.reach.holders.extend(parameters);
            }
        }
    }

    fn store_in_changed_arguments(&mut self, arguments: &[TypedArgument]) {
        if !arguments
            .iter()
            .any(|argument| self.reach.argument_lends(argument))
        {
            return;
        }
        let changed = arguments
            .iter()
            .filter_map(ChangedArgument::of)
            .filter_map(|changed| changed.root());
        self.reach.holders.extend(changed);
    }
}
