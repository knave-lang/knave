use super::searched_function::SearchedFunction;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::loans::access::Change;
use crate::ownership::loans::loan_conflict::LoanConflict;
use crate::ownership::loans::loan_holder::LoanHolder;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_access::PlaceAccess;
use crate::types::{
    PassedCall, TailCalls, Type, TypedArgument, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda,
};

pub struct TailCallClashes<'s, 'p>(pub &'s SearchedFunction<'s, 'p>);

impl<'p> TailCallClashes<'_, 'p> {
    pub fn found(&self) -> Vec<Diagnostic> {
        let Some((TypedBodyItem::Expr(tail), before)) = self.0.lambda.body.items.split_last()
        else {
            return Vec::new();
        };
        (before.iter().enumerate())
            .filter_map(|(position, item)| match item {
                TypedBodyItem::Let(holder, value) => {
                    let closure = self.kept_closure(value)?;
                    let holder = holder.binding;
                    let is_used = (before[position + 1..].iter())
                        .any(|item| item.expr().mentions_local(holder));
                    let turns = (!is_used).then(|| self.turns_without(holder, tail))?;
                    (turns.into_iter()).find_map(|next| self.clash(closure, (holder, next)))
                }
                TypedBodyItem::Expr(_) => None,
            })
            .collect()
    }

    fn kept_closure(&self, value: &'p TypedExpr) -> Option<&'p TypedLambda> {
        let rust_types = self.0.program.declarations.types().rust_types();
        match (&value.ty, PassedCall::of(value)?.arguments) {
            (Type::Named(vector, items), [item])
                if rust_types.is_vector(*vector) && *items == [item.value.ty.clone()] =>
            {
                self.0.places.returned_closure(&item.value)
            }
            _ => self.0.places.returned_closure(value),
        }
    }

    fn turns_without(&self, holder: BindingId, value: &'p TypedExpr) -> Vec<&'p [TypedArgument]> {
        if let Some(next) = TailCalls::recurrence(Some(self.0.binding), value) {
            return (!value.mentions_local(holder))
                .then_some(next)
                .into_iter()
                .collect();
        }
        match &value.kind {
            TypedExprKind::Control(TypedControl::If(condition, then, otherwise))
                if !condition.mentions_local(holder) =>
            {
                [then, otherwise]
                    .map(|branch| self.turns_without(holder, branch))
                    .concat()
            }
            _ => Vec::new(),
        }
    }

    fn clash(
        &self,
        closure: &'p TypedLambda,
        (holder, next): (BindingId, &[TypedArgument]),
    ) -> Option<Diagnostic> {
        let parameters: Vec<_> = self.0.lambda.params.iter().collect();
        let lent = self.0.places.owned_by(&parameters, closure);
        parameters
            .iter()
            .zip(next)
            .find_map(|(parameter, argument)| {
                let next = &argument.value;
                if next.place_root() == Some(parameter.binding) {
                    return None;
                }
                let changed =
                    PlaceAccess::new(LoanPlace::whole(parameter.binding), &Change, next.span);
                (lent.iter())
                    .find_map(|lent| LoanConflict::found(&changed, lent, LoanHolder::Value(holder)))
                    .map(|conflict| conflict.diagnostic(&self.0.program.bindings))
            })
    }
}
