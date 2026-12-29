use rustc_hash::FxHashMap;

use super::clash_search::ClashSearch;
use super::problems::{ClosureClashProblems, LentUse};
use super::run_forms::RunForms;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::source::Span;
use crate::types::{TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda};

pub struct MovedLoans<'s, 'p> {
    search: &'s ClashSearch<'p>,
    named: FxHashMap<BindingId, &'p TypedLambda>,
}

struct TakenPlace<'p> {
    place: LoanPlace,
    value: &'p TypedExpr,
}

impl<'s, 'p> MovedLoans<'s, 'p> {
    pub fn new(search: &'s ClashSearch<'p>, forms: &RunForms<'p>) -> Self {
        let named = (forms.blocks.iter())
            .flat_map(|block| &block.items)
            .filter_map(|item| match item {
                TypedBodyItem::Let(binder, value) => Some((binder.binding, value.lambda_value()?)),
                TypedBodyItem::Expr(_) => None,
            })
            .collect();
        Self { search, named }
    }

    pub fn in_block(&self, block: &'p TypedBlock) -> Vec<Diagnostic> {
        (block.items.iter().enumerate())
            .flat_map(|(position, item)| {
                let later = &block.items[position + 1..];
                (self.taken_by_closures_in(item.expr()).into_iter())
                    .filter_map(move |taken| self.clash(&taken, later))
            })
            .collect()
    }

    fn taken_by_closures_in(&self, value: &'p TypedExpr) -> Vec<TakenPlace<'p>> {
        (self.search.forms().in_value(value).values.into_iter())
            .filter_map(|value| match &value.kind {
                TypedExprKind::Fn(closure) => self.returned_capture(closure),
                _ => None,
            })
            .collect()
    }

    fn returned_capture(&self, closure: &'p TypedLambda) -> Option<TakenPlace<'p>> {
        let value = closure.body.tail()?;
        let place = LoanPlace::of(value)?;
        (closure.facts.moved_capture_bindings())
            .contains(&place.root())
            .then_some(TakenPlace { place, value })
    }

    fn clash(&self, taken: &TakenPlace<'p>, later: &'p [TypedBodyItem]) -> Option<Diagnostic> {
        (later.iter())
            .flat_map(|item| self.search.uses().of(item.expr()))
            .find_map(|used| {
                let holder = used.place.root();
                let lent = self.lent_to(holder, taken)?;
                let clash = LentUse {
                    place: self.search.names().place(&taken.place),
                    used: taken.value.span,
                    lent,
                };
                Some(ClosureClashProblems::moved_into_a_closure(
                    &clash,
                    self.search.names().local(holder),
                    used.value.span,
                ))
            })
    }

    fn lent_to(&self, holder: BindingId, taken: &TakenPlace<'p>) -> Option<Span> {
        let closure = self.named.get(&holder)?;
        (self.search.owned_places_lent_to(closure).iter())
            .find(|lent| lent.place.overlaps(&taken.place))
            .map(|lent| lent.value.span)
    }
}
