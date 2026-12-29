use super::clash_search::ClashSearch;
use super::problems::{ClosureClashProblems, LentUse};
use super::sure_uses::SureUse;
use crate::core::{BindingId, ReferenceKind};
use crate::diagnostic::Diagnostic;
use crate::types::{
    PassedCall, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda,
};

pub struct OperandClashes<'s, 'p> {
    search: &'s ClashSearch<'p>,
}

impl<'s, 'p> OperandClashes<'s, 'p> {
    pub fn new(search: &'s ClashSearch<'p>) -> Self {
        Self { search }
    }

    pub fn at(&self, value: &'p TypedExpr) -> Vec<Diagnostic> {
        let Some(call) = PassedCall::of(value) else {
            return Vec::new();
        };
        if !self.search.operands().holds_each_operand(&call) {
            return Vec::new();
        }
        let mut found = self.uses_beside_a_changing_closure(&call);
        found.extend(self.locals_dropped_beneath_an_operand(&call));
        found
    }

    fn uses_beside_a_changing_closure(&self, call: &PassedCall<'p>) -> Vec<Diagnostic> {
        (call.arguments.iter().enumerate())
            .filter_map(|(position, argument)| {
                let closure = self.search.held().held_by(&argument.value)?;
                Some((position, self.changed_by(closure)))
            })
            .flat_map(|(position, changed)| {
                (call.arguments[position + 1..].iter())
                    .filter_map(move |later| self.clash(&changed, &later.value))
            })
            .collect()
    }

    fn changed_by(&self, closure: &'p TypedLambda) -> Vec<SureUse<'p>> {
        let mut lent = self.search.uses().lent_to(closure);
        lent.retain(|lent| lent.kind == ReferenceKind::Mutable);
        lent
    }

    fn clash(&self, changed: &[SureUse<'p>], later: &'p TypedExpr) -> Option<Diagnostic> {
        if changed.is_empty() {
            return None;
        }
        let (lent, used) = (self.search.uses().of(later).into_iter()).find_map(|used| {
            let lent = changed
                .iter()
                .find(|lent| lent.place.overlaps(&used.place))?;
            Some((lent, used))
        })?;
        let clash = LentUse {
            place: self.search.names().place(&used.place),
            used: used.value.span,
            lent: lent.value.span,
        };
        Some(match used.kind {
            ReferenceKind::Mutable => ClosureClashProblems::changed_beside_a_closure(&clash),
            ReferenceKind::Shared => ClosureClashProblems::borrowed_beside_a_closure(&clash),
        })
    }

    fn locals_dropped_beneath_an_operand(&self, call: &PassedCall<'p>) -> Vec<Diagnostic> {
        (call.arguments.iter())
            .filter_map(|argument| match &argument.value.kind {
                TypedExprKind::Control(TypedControl::Block(block)) => self.dropped_beneath(block),
                _ => None,
            })
            .collect()
    }

    fn dropped_beneath(&self, block: &'p TypedBlock) -> Option<Diagnostic> {
        let TypedExprKind::Fn(closure) = &block.tail()?.kind else {
            return None;
        };
        let lent = self.search.owned_places_lent_to(closure);
        lent.iter().find_map(|lent| {
            let dropped = Self::binder_in(block, lent.place.root())?;
            let clash = LentUse {
                place: self.search.names().place(&lent.place),
                used: lent.value.span,
                lent: lent.value.span,
            };
            Some(ClosureClashProblems::dropped_beneath_a_closure(
                &clash,
                dropped.span,
            ))
        })
    }

    fn binder_in(block: &TypedBlock, binding: BindingId) -> Option<&TypedBinder> {
        block.items.iter().find_map(|item| match item {
            TypedBodyItem::Let(binder, _) => {
                Some(binder).filter(|binder| binder.binding == binding)
            }
            TypedBodyItem::Expr(_) => None,
        })
    }
}
