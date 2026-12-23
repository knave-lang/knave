use super::call_borrows::CallBorrows;
use crate::core::FieldLabel;
use crate::ownership::aliases::LetAliases;
use crate::types::{
    PassedCall, ReturnedValues, TypedArgument, TypedBlock, TypedBodyItem, TypedControl,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedStructExpr,
};

pub(super) enum ClosureUse<'e> {
    Called(&'e TypedLambda, &'e [TypedArgument]),
    PassedToCall(&'e TypedLambda, PassedCall<'e>, usize),
    Returned(&'e TypedLambda),
    NeedsAnyLength(&'e TypedLambda),
    Held(&'e TypedLambda),
    HeldFunctionCalled(PassedCall<'e>),
}

pub(super) struct ClosureUses<'c, 'e> {
    aliases: &'c LetAliases<'e>,
    calls: &'c CallBorrows<'e>,
    values: &'c ReturnedValues<'e>,
    uses: Vec<ClosureUse<'e>>,
}

impl<'c, 'e> ClosureUses<'c, 'e> {
    pub(super) fn new(
        aliases: &'c LetAliases<'e>,
        calls: &'c CallBorrows<'e>,
        values: &'c ReturnedValues<'e>,
    ) -> Self {
        Self {
            aliases,
            calls,
            values,
            uses: Vec::new(),
        }
    }

    pub(super) fn in_definition(mut self, definition: &'e TypedDefinition) -> Vec<ClosureUse<'e>> {
        if let Some(tail) = (definition.value.lambda_value()).and_then(|value| value.body.tail()) {
            self.returned(tail);
        }
        self.expression(&definition.value);
        self.uses
    }

    fn returned(&mut self, value: &'e TypedExpr) {
        let values = self.values.of_value(value).into_iter();
        let closures: Vec<_> = values.filter_map(|value| self.closure(value)).collect();
        (self.uses).extend(closures.into_iter().map(ClosureUse::Returned));
    }

    fn closure(&self, value: &'e TypedExpr) -> Option<&'e TypedLambda> {
        if !matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(_))) {
            return None;
        }
        match &self.aliases.resolve(value).kind {
            TypedExprKind::Fn(closure) => Some(closure),
            _ => None,
        }
    }

    fn expression(&mut self, expr: &'e TypedExpr) {
        if let Some(closure) = self.closure(expr) {
            self.uses.push(ClosureUse::Held(closure));
            return;
        }
        match &expr.kind {
            TypedExprKind::Fn(function) => self.block(&function.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.stored_in_fields(fields);
                self.each(expr);
            }
            _ => self.call_or_parts(expr),
        }
    }

    fn stored_in_fields(&mut self, fields: &'e [(FieldLabel, TypedExpr)]) {
        let stored = fields.iter().filter_map(|(_, value)| self.closure(value));
        let stored: Vec<_> = stored.map(ClosureUse::NeedsAnyLength).collect();
        self.uses.extend(stored);
    }

    fn call_or_parts(&mut self, expr: &'e TypedExpr) {
        match PassedCall::of(expr) {
            Some(call) => self.call(call),
            None => self.each(expr),
        }
    }

    fn each(&mut self, expr: &'e TypedExpr) {
        for child in expr.children() {
            self.expression(child);
        }
    }

    fn block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            let names_a_closure = matches!(item, TypedBodyItem::Let(binder, value)
                if !binder.annotated && self.closure(value).is_some());
            if !names_a_closure {
                self.expression(item.expr());
            }
        }
    }

    fn matched(&mut self, matched: &'e TypedMatch) {
        self.expression(&matched.value);
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn call(&mut self, call: PassedCall<'e>) {
        self.callee(call);
        for (position, argument) in call.arguments.iter().enumerate() {
            match self.closure(&argument.value) {
                Some(closure) if Self::calls_a_local(call) => {
                    self.uses.push(ClosureUse::NeedsAnyLength(closure));
                }
                Some(closure) if self.calls.declares_a_function(call, position) => {
                    (self.uses).push(ClosureUse::PassedToCall(closure, call, position));
                }
                _ => self.expression(&argument.value),
            }
        }
    }

    fn calls_a_local(call: PassedCall) -> bool {
        matches!(call.callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
    }

    fn callee(&mut self, call: PassedCall<'e>) {
        if let Some(closure) = self.closure(call.callee) {
            self.uses.push(ClosureUse::Called(closure, call.arguments));
            return;
        }
        if !matches!(
            call.callee.kind,
            TypedExprKind::Fn(_) | TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_))
        ) {
            self.uses.push(ClosureUse::HeldFunctionCalled(call));
        }
        self.expression(call.callee);
    }
}
