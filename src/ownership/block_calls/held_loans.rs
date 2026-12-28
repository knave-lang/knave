use std::cell::OnceCell;

use super::held_loan::HeldLoan;
use super::used_place::UsedPlace;
use crate::core::ReferenceKind;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, Type, TypedControl, TypedExpr, TypedExprKind, TypedProgram};

pub(super) struct HeldLoans<'p> {
    program: &'p TypedProgram,
    ties: OnceCell<ResultTies<'p>>,
}

impl<'p> HeldLoans<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            ties: OnceCell::new(),
        }
    }

    pub(super) fn are_broken(&self, holder: &TypedExpr, later: &TypedExpr) -> bool {
        (self.held_by(holder, ReferenceKind::Mutable).iter()).any(|loan| loan.is_broken_by(later))
    }

    fn held_by<'e>(&self, value: &'e TypedExpr, kind: ReferenceKind) -> Vec<HeldLoan<'e>> {
        if let Some(place) = UsedPlace::of(value) {
            return vec![HeldLoan::new(place, kind)];
        }
        (self.sources(value, kind).into_iter())
            .flat_map(|(source, kind)| self.held_by(source, kind))
            .collect()
    }

    fn sources<'e>(
        &self,
        value: &'e TypedExpr,
        kind: ReferenceKind,
    ) -> Vec<(&'e TypedExpr, ReferenceKind)> {
        let parts = match (&value.kind, PassedCall::of(value)) {
            (_, Some(call)) => return self.arguments_held_by_the_result(call, kind),
            (TypedExprKind::Control(control @ TypedControl::If(..)), _) => control.results(),
            (TypedExprKind::Borrow(borrowed, lent), _) => return vec![(lent, *borrowed)],
            _ => value.children(),
        };
        parts.into_iter().map(|part| (part, kind)).collect()
    }

    fn arguments_held_by_the_result<'e>(
        &self,
        call: PassedCall<'e>,
        kind: ReferenceKind,
    ) -> Vec<(&'e TypedExpr, ReferenceKind)> {
        let ties = self.ties().of(call);
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        (call.arguments.iter().enumerate())
            .filter(|(position, _)| {
                (ties.as_ref()).is_none_or(|ties| ties.tie_at(*position).is_some())
            })
            .map(|(position, argument)| {
                let lent = Self::kind_lent_to(parameters.get(position), kind);
                (&argument.value, lent)
            })
            .collect()
    }

    fn ties(&self) -> &ResultTies<'p> {
        self.ties.get_or_init(|| ResultTies::new(self.program))
    }

    fn kind_lent_to(parameter: Option<&Type>, result: ReferenceKind) -> ReferenceKind {
        match parameter {
            Some(Type::Ref(..)) => ReferenceKind::Shared,
            Some(Type::Mut(..)) => ReferenceKind::Mutable,
            _ => result,
        }
    }
}
