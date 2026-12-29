use super::clash_search::ClashSearch;
use super::problems::{ClosureClashProblems, LentUse};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::types::{
    TailCalls, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda,
};

pub struct TailCallClashes<'s, 'p> {
    search: &'s ClashSearch<'p>,
    function: BindingId,
    parameters: &'p [TypedBinder],
}

impl<'s, 'p> TailCallClashes<'s, 'p> {
    pub fn new(search: &'s ClashSearch<'p>, function: BindingId, lambda: &'p TypedLambda) -> Self {
        Self {
            search,
            function,
            parameters: &lambda.params,
        }
    }

    pub fn in_body(&self, body: &'p TypedBlock) -> Vec<Diagnostic> {
        (body.items.iter().enumerate())
            .filter_map(|(position, item)| match item {
                TypedBodyItem::Let(binder, value) => {
                    let closure = self.search.held().returned_by(value)?;
                    let calls = self.calls_after(binder.binding, &body.items[position + 1..]);
                    self.clash(binder.binding, closure, &calls)
                }
                TypedBodyItem::Expr(_) => None,
            })
            .collect()
    }

    fn clash(
        &self,
        holder: BindingId,
        closure: &'p TypedLambda,
        calls: &[&'p [TypedArgument]],
    ) -> Option<Diagnostic> {
        let lent = self.search.owned_places_lent_to(closure);
        lent.iter().find_map(|lent| {
            let position =
                (self.parameters.iter()).position(|parameter| lent.place.is_part_of(parameter))?;
            let changed = calls.iter().find_map(|arguments| {
                let next = &arguments.get(position)?.value;
                (!self.keeps(position, next)).then_some(next)
            })?;
            let clash = LentUse {
                place: self.search.names().local(lent.place.root()).to_string(),
                used: changed.span,
                lent: lent.value.span,
            };
            Some(ClosureClashProblems::changed_by_the_next_turn(
                &clash,
                self.search.names().local(holder),
            ))
        })
    }

    fn keeps(&self, position: usize, next: &TypedExpr) -> bool {
        LoanPlace::of(next).is_some_and(|place| place.root() == self.parameters[position].binding)
    }

    fn calls_after(
        &self,
        holder: BindingId,
        items: &'p [TypedBodyItem],
    ) -> Vec<&'p [TypedArgument]> {
        let Some((TypedBodyItem::Expr(tail), before)) = items.split_last() else {
            return Vec::new();
        };
        if before.iter().any(|item| item.expr().mentions_local(holder)) {
            return Vec::new();
        }
        self.calls_in(holder, tail)
    }

    fn calls_in(&self, holder: BindingId, value: &'p TypedExpr) -> Vec<&'p [TypedArgument]> {
        if let Some(arguments) = TailCalls::recurrence(Some(self.function), value) {
            let takes_the_holder =
                (arguments.iter()).any(|argument| argument.value.mentions_local(holder));
            return (!takes_the_holder)
                .then_some(arguments)
                .into_iter()
                .collect();
        }
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => {
                self.calls_after(holder, &block.items)
            }
            TypedExprKind::Control(TypedControl::If(condition, then, otherwise))
                if !condition.mentions_local(holder) =>
            {
                let mut calls = self.calls_in(holder, then);
                calls.extend(self.calls_in(holder, otherwise));
                calls
            }
            _ => Vec::new(),
        }
    }
}
