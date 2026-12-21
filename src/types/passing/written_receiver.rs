use super::passing_tables::PassingTables;
use super::referent_traits::ReferentTraits;
use crate::core::ReferenceKind;
use crate::diagnostic::Diagnostic;
use crate::types::borrow_rules::BorrowRules;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::{Borrow, TypedExpr, TypedExprKind};
use crate::types::unifier::Unifier;

pub(in crate::types) struct WrittenReceiver<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
}

impl<'a> WrittenReceiver<'a> {
    pub(in crate::types) fn new(tables: PassingTables<'a>, unifier: &'a mut Unifier) -> Self {
        Self { tables, unifier }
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
        if !self
            .referent_traits()
            .is_known_with_bounds_of(receiver, referent)
        {
            return None;
        }
        Some(
            BorrowRules::new(self.tables, self.unifier)
                .fit(parameter, &reference, value.span)
                .map(|()| Borrow::None),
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
