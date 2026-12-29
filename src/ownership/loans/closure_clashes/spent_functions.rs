use rustc_hash::FxHashSet;

use super::clash_search::ClashSearch;
use super::problems::ClosureClashProblems;
use super::run_forms::RunForms;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::moved_value_problems::MoveSpans;
use crate::ownership::owned_functions::OwnedFunctions;
use crate::source::Span;
use crate::types::{
    Borrow, ClosureKind, PassedCall, Type, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf,
};

pub struct SpentFunctions<'s, 'p> {
    search: &'s ClashSearch<'p>,
    parameters: FxHashSet<BindingId>,
}

struct SpendingClosure {
    name: BindingId,
    function: BindingId,
    moved: Span,
}

impl<'s, 'p> SpentFunctions<'s, 'p> {
    pub fn new(search: &'s ClashSearch<'p>, function: &TypedLambda) -> Self {
        let stored = search.operands().stored_functions();
        Self {
            search,
            parameters: OwnedFunctions::except(stored).passed_to(function).collect(),
        }
    }

    pub fn among(&self, forms: &RunForms<'p>) -> Vec<Diagnostic> {
        if self.parameters.is_empty() {
            return Vec::new();
        }
        let named = self.named_in(forms);
        let mut found: Vec<Diagnostic> = (forms.values.iter())
            .filter_map(|value| self.kept_by_a_method(value, &named))
            .collect();
        found.extend((named.iter()).filter_map(|closure| self.called_again(closure, forms)));
        found
    }

    fn named_in(&self, forms: &RunForms<'p>) -> Vec<SpendingClosure> {
        (forms.blocks.iter())
            .flat_map(|block| &block.items)
            .filter_map(|item| match item {
                TypedBodyItem::Let(binder, value) => {
                    let (function, moved) = self.spent_by(value.lambda_value()?)?;
                    Some(SpendingClosure {
                        name: binder.binding,
                        function,
                        moved,
                    })
                }
                TypedBodyItem::Expr(_) => None,
            })
            .collect()
    }

    fn spent_by(&self, closure: &TypedLambda) -> Option<(BindingId, Span)> {
        let forms = self.search.forms().in_block(&closure.body);
        (forms.values.into_iter())
            .filter_map(PassedCall::of)
            .find_map(|call| self.spent_in(&call))
    }

    fn spent_in(&self, call: &PassedCall<'_>) -> Option<(BindingId, Span)> {
        let operands = self.search.operands();
        let is_taken = operands.called_function(call.callee).is_some()
            || operands.is_written_method(call.callee);
        let taken = call.callee.ty.parameters().filter(|_| is_taken)?;
        (call.arguments.iter().zip(taken))
            .filter(|(argument, parameter)| {
                argument.borrow == Borrow::None && matches!(parameter, Type::Function(..))
            })
            .find_map(|(argument, _)| {
                let function = Self::local(&argument.value)?;
                (self.parameters.contains(&function)).then_some((function, argument.value.span))
            })
    }

    fn kept_by_a_method(&self, value: &TypedExpr, named: &[SpendingClosure]) -> Option<Diagnostic> {
        let call = PassedCall::of(value)?;
        if !self.search.operands().is_written_method(call.callee) {
            return None;
        }
        (call.arguments.iter().zip(call.callee.ty.parameters()?))
            .filter(|(_, parameter)| matches!(parameter, Type::Function(ClosureKind::Fn, ..)))
            .find_map(|(argument, _)| {
                let (function, moved) = self.spent_by_operand(&argument.value, named)?;
                Some(ClosureClashProblems::passed_where_it_runs_again(
                    self.search.names().local(function),
                    moved,
                    argument.value.span,
                ))
            })
    }

    fn spent_by_operand(
        &self,
        operand: &TypedExpr,
        named: &[SpendingClosure],
    ) -> Option<(BindingId, Span)> {
        if let Some(closure) = operand.lambda_value() {
            return self.spent_by(closure);
        }
        let name = Self::local(operand)?;
        (named.iter())
            .find(|closure| closure.name == name)
            .map(|closure| (closure.function, closure.moved))
    }

    fn called_again(&self, closure: &SpendingClosure, forms: &RunForms<'p>) -> Option<Diagnostic> {
        let calls = self.calls_in_turn(closure.name, forms.blocks.first()?);
        let [moved, used] = *calls.first_chunk::<2>()?;
        Some(ClosureClashProblems::called_again(
            self.search.names().local(closure.name),
            self.search.names().local(closure.function),
            MoveSpans { used, moved },
        ))
    }

    fn calls_in_turn(&self, closure: BindingId, block: &TypedBlock) -> Vec<Span> {
        (block.expressions())
            .flat_map(|value| self.calls_of(closure, value))
            .collect()
    }

    fn calls_of(&self, closure: BindingId, value: &TypedExpr) -> Vec<Span> {
        if let Some(call) = PassedCall::of(value) {
            let own = (Self::local(call.callee) == Some(closure)).then_some(call.callee.span);
            return (self.search.operands().evaluated(&call).into_iter())
                .flat_map(|(_, argument)| self.calls_of(closure, &argument.value))
                .chain(own)
                .collect();
        }
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => {
                self.calls_in_turn(closure, block)
            }
            TypedExprKind::Control(TypedControl::If(condition, then, otherwise)) => {
                let mut calls = self.calls_of(closure, condition);
                calls.extend(Self::longest([
                    self.calls_of(closure, then),
                    self.calls_of(closure, otherwise),
                ]));
                calls
            }
            _ => Vec::new(),
        }
    }

    fn longest(branches: [Vec<Span>; 2]) -> Vec<Span> {
        (branches.into_iter())
            .max_by_key(Vec::len)
            .unwrap_or_default()
    }

    fn local(value: &TypedExpr) -> Option<BindingId> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(binding),
            _ => None,
        }
    }
}
