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
        let reference = self.passed_reference(parameter, other_parameters, value)?;
        Some(
            BorrowRules::new(self.tables, self.unifier)
                .fit(parameter, &reference, value.span)
                .map(|()| Borrow::None),
        )
    }

    fn passed_reference(
        &self,
        parameter: &Type,
        other_parameters: &[Type],
        value: &TypedExpr,
    ) -> Option<Type> {
        let receiver = self.receiver_variable(parameter)?;
        if Self::is_shared(receiver, other_parameters) {
            return None;
        }
        let reference = self.written_reference(value)?;
        let referent = reference.referent();
        let traits = self.referent_traits();
        traits
            .has_every_bound_of(receiver, referent)
            .then_some(reference)
    }

    fn written_reference(&self, value: &TypedExpr) -> Option<Type> {
        let TypedExprKind::Borrow(ReferenceKind::Shared, written) = &value.kind else {
            return None;
        };
        let reference = self.unifier.substitution().resolve(&written.ty);
        matches!(reference, Type::Ref(..)).then_some(reference)
    }

    fn receiver_variable(&self, parameter: &Type) -> Option<TypeVar> {
        let Type::Ref(_, receiver) = self.unifier.substitution().shallow(parameter) else {
            return None;
        };
        match *receiver {
            Type::Var(variable) => Some(variable),
            _ => None,
        }
    }

    fn is_shared(receiver: TypeVar, other_parameters: &[Type]) -> bool {
        let receiver = Type::Var(receiver);
        other_parameters
            .iter()
            .any(|other| other.contains(&receiver))
    }

    fn referent_traits(&self) -> ReferentTraits<'_> {
        let traits = &self.tables.declarations.traits().table;
        ReferentTraits::new(self.unifier, traits, self.tables.declared_bounds())
    }
}
