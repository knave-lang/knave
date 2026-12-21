use super::passing_tables::PassingTables;
use super::referent_traits::ReferentTraits;
use crate::core::ReferenceKind;
use crate::diagnostic::Diagnostic;
use crate::types::borrow_rules::BorrowRules;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::pending_receiver::PendingReceiver;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::{Borrow, TypedExpr, TypedExprKind};
use crate::types::unifier::Unifier;

pub(in crate::types) struct WrittenReceiver<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
    deferred: &'a mut DeferredDecisions,
}

impl<'a> WrittenReceiver<'a> {
    pub(in crate::types) fn new(
        tables: PassingTables<'a>,
        unifier: &'a mut Unifier,
        deferred: &'a mut DeferredDecisions,
    ) -> Self {
        Self {
            tables,
            unifier,
            deferred,
        }
    }

    pub(in crate::types) fn pass(
        &mut self,
        parameter: &Type,
        other_parameters: &[Type],
        value: &TypedExpr,
    ) -> Option<Result<Borrow, Diagnostic>> {
        let TypedExprKind::Borrow(ReferenceKind::Shared, written) = &value.kind else {
            return None;
        };
        let receiver = self.receiver_variable(parameter)?;
        if self.is_shared(receiver, other_parameters) {
            return None;
        }
        let reference = self.unifier.resolve(&written.ty);
        let Type::Ref(_, referent) = &reference else {
            return None;
        };
        let referent_is_unknown = self.referent_traits().is_unknown(referent);
        let pending = PendingReceiver {
            receiver,
            bounds: self.unifier.bounds(receiver).to_vec(),
            reference,
            span: value.span,
        };
        if referent_is_unknown {
            self.deferred.receivers.push(pending);
            return Some(Ok(Borrow::None));
        }
        Some(self.decide(&pending).map(|()| Borrow::None))
    }

    pub(in crate::types) fn decide_pending(&mut self) -> Vec<Diagnostic> {
        let pending = std::mem::take(&mut self.deferred.receivers);
        pending
            .iter()
            .filter_map(|receiver| self.decide(receiver).err())
            .collect()
    }

    fn decide(&mut self, pending: &PendingReceiver) -> Result<(), Diagnostic> {
        let reference = self.unifier.resolve(&pending.reference);
        let referent = reference.referent().clone();
        let traits = self.referent_traits();
        let takes_referent =
            traits.is_open(&referent) || traits.has_every_bound(&pending.bounds, &referent);
        let chosen = if takes_referent { referent } else { reference };
        BorrowRules::new(self.tables, self.unifier).fit(
            &Type::Var(pending.receiver),
            &chosen,
            pending.span,
        )
    }

    fn receiver_variable(&self, parameter: &Type) -> Option<TypeVar> {
        let Type::Ref(_, receiver) = self.unifier.shallow(parameter) else {
            return None;
        };
        match self.unifier.shallow(&receiver) {
            Type::Var(variable) => Some(variable),
            _ => None,
        }
    }

    fn is_shared(&self, receiver: TypeVar, other_parameters: &[Type]) -> bool {
        let receiver = Type::Var(receiver);
        other_parameters
            .iter()
            .any(|other| self.unifier.resolve(other).contains(&receiver))
    }

    fn referent_traits(&self) -> ReferentTraits<'_> {
        ReferentTraits::new(self.unifier, &self.tables.declarations.traits().table)
    }
}
