use rustc_hash::FxHashMap;

use super::call_borrows::CallBorrows;
use super::callback_input::CallbackInput;
use super::passage::Passage;
use super::reference_layers::ReferenceLayers;
use super::stored_argument::StoredArgument;
use crate::core::BindingId;
use crate::types::{
    ChangedArgument, PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedMatch,
};

#[derive(Clone, Copy)]
pub(super) enum BorrowSource<'e> {
    Definition,
    Value(&'e TypedExpr, &'e Type),
    Argument(&'e TypedArgument, &'e Type),
    Stored(StoredArgument<'e>),
    Callback(CallbackInput<'e>),
    Closure,
    AnyCaller,
}

impl BorrowSource<'_> {
    pub(super) fn may_lend(&self, depth: usize, layers: ReferenceLayers) -> bool {
        match self {
            Self::Stored(stored) => layers.hold_a_borrow_as_passed(stored.argument(), depth),
            _ => true,
        }
    }

    pub(super) fn passage(&self, calls: &CallBorrows) -> Passage {
        match self {
            Self::Stored(stored) => calls.passage_of_stored(*stored),
            _ => Passage::Certain,
        }
    }
}

#[derive(Default)]
pub(super) struct BorrowSources<'e> {
    types: FxHashMap<BindingId, &'e Type>,
    sources: FxHashMap<BindingId, Vec<BorrowSource<'e>>>,
    repeated: Vec<&'e [TypedBinder]>,
}

impl<'e> BorrowSources<'e> {
    pub(super) fn in_definition(value: &'e TypedExpr) -> Self {
        let mut sources = Self::default();
        match &value.kind {
            TypedExprKind::Fn(function) => sources.function(function, |_| BorrowSource::Definition),
            _ => sources.expression(value),
        }
        sources
    }

    pub(super) fn type_of(&self, binding: BindingId) -> Option<&'e Type> {
        self.types.get(&binding).copied()
    }

    pub(super) fn of(&self, binding: BindingId) -> &[BorrowSource<'e>] {
        self.sources.get(&binding).map_or(&[], Vec::as_slice)
    }

    pub(super) fn definition_parameters(&self) -> impl Iterator<Item = BindingId> + '_ {
        (self.sources.iter())
            .filter(|(_, sources)| matches!(sources.first(), Some(BorrowSource::Definition)))
            .map(|(binding, _)| *binding)
    }

    fn function(
        &mut self,
        function: &'e TypedLambda,
        source_at: impl Fn(usize) -> BorrowSource<'e>,
    ) {
        for (position, parameter) in function.params.iter().enumerate() {
            self.bind(parameter, source_at(position));
        }
        self.repeated.push(&function.params);
        self.block(&function.body);
        self.repeated.pop();
    }

    fn bind(&mut self, binder: &'e TypedBinder, source: BorrowSource<'e>) {
        self.types.insert(binder.binding, &binder.ty);
        self.flow_into(binder.binding, source);
    }

    fn flow_into(&mut self, binding: BindingId, source: BorrowSource<'e>) {
        self.sources.entry(binding).or_default().push(source);
    }

    fn block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => self.bound(binder, value),
                TypedBodyItem::Expr(value) => self.expression(value),
            }
        }
    }

    fn bound(&mut self, binder: &'e TypedBinder, value: &'e TypedExpr) {
        self.bind(binder, BorrowSource::Value(value, &binder.ty));
        match &value.kind {
            TypedExprKind::Fn(closure) => self.function(closure, |_| BorrowSource::Closure),
            _ => self.expression(value),
        }
    }

    fn expression(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(closure) => self.function(closure, |_| BorrowSource::AnyCaller),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Recur(arguments) => {
                let repeated = self.repeated.last().copied().unwrap_or_default();
                self.pass(repeated, arguments);
                self.each(expr);
            }
            _ => self.call_or_parts(expr),
        }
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

    fn matched(&mut self, matched: &'e TypedMatch) {
        self.expression(&matched.value);
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.bind(binder, BorrowSource::Value(&matched.value, &binder.ty));
            }
            self.block(&arm.body);
        }
    }

    fn pass(&mut self, parameters: &'e [TypedBinder], arguments: &'e [TypedArgument]) {
        for (parameter, argument) in parameters.iter().zip(arguments) {
            self.bind(parameter, BorrowSource::Argument(argument, &parameter.ty));
        }
    }

    fn call(&mut self, call: PassedCall<'e>) {
        match &call.callee.kind {
            TypedExprKind::Fn(repeated) => {
                self.function(repeated, |position| match call.arguments.get(position) {
                    Some(argument) => {
                        BorrowSource::Argument(argument, &repeated.params[position].ty)
                    }
                    None => BorrowSource::AnyCaller,
                });
            }
            _ => self.expression(call.callee),
        }
        for (position, argument) in call.arguments.iter().enumerate() {
            self.stores(position, call);
            self.argument(argument, position, call);
        }
    }

    fn argument(&mut self, argument: &'e TypedArgument, position: usize, call: PassedCall<'e>) {
        match &argument.value.kind {
            TypedExprKind::Fn(callback) => self.function(callback, |input| {
                BorrowSource::Callback(CallbackInput {
                    call,
                    callback: position,
                    input,
                })
            }),
            _ => self.expression(&argument.value),
        }
    }

    fn stores(&mut self, position: usize, call: PassedCall<'e>) {
        let changed = ChangedArgument::of(&call.arguments[position]);
        let Some(target) = changed.and_then(|changed| changed.root()) else {
            return;
        };
        for other in (0..call.arguments.len()).filter(|other| *other != position) {
            let stored = StoredArgument {
                call,
                changed: position,
                position: other,
            };
            self.flow_into(target, BorrowSource::Stored(stored));
        }
    }
}
