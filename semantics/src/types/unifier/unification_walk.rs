use super::deferred_equality::DeferredEquality;
use super::postponed::Postponed;
use super::projected_pair::ProjectedPair;
use super::substitution::Substitution;
use super::unify_error::UnifyError;
use super::variable_table::VariableTable;
use crate::source::Span;
use crate::types::obligations::{Obligation, ObligationSite};
use crate::types::occurs_check::OccursCheck;
use crate::types::projection::ProjectionTable;
use crate::types::text_erasure::TextErasure;
use crate::types::text_meet::TextMeet;
use crate::types::ty::{Type, TypeVar};

pub(super) struct UnificationWalk<'u> {
    variables: &'u mut VariableTable,
    postponed: &'u mut Postponed,
    projections: &'u ProjectionTable,
    text_erasure: TextErasure,
}

impl<'u> UnificationWalk<'u> {
    pub(super) fn new(
        variables: &'u mut VariableTable,
        postponed: &'u mut Postponed,
        projections: &'u ProjectionTable,
    ) -> Self {
        Self {
            variables,
            postponed,
            projections,
            text_erasure: TextErasure::default(),
        }
    }

    pub(super) fn unify_erasing_text(
        mut self,
        expected: &Type,
        found: &Type,
        span: Span,
    ) -> Result<TextMeet, UnifyError> {
        self.text_erasure.begin();
        self.unify(expected, found, span)?;
        Ok(self.text_erasure.finish())
    }

    pub(super) fn unify(
        &mut self,
        expected: &Type,
        found: &Type,
        span: Span,
    ) -> Result<(), UnifyError> {
        let substitution = Substitution::new(self.variables);
        let (expected, found) = (substitution.shallow(expected), substitution.shallow(found));
        let shallow = |candidate: &Type| substitution.shallow(candidate);
        if let Some(layers) = self.text_erasure.erased_layers(&expected, &found, shallow) {
            self.text_erasure.meet(layers);
            return Ok(());
        }
        match (expected, found) {
            (Type::Var(left), Type::Var(right)) => self.unify_vars(left, right),
            (Type::Var(var), other) | (other, Type::Var(var)) => {
                self.bind_checked(var, other, span)
            }
            (
                Type::Function(_, left_parameters, left_result),
                Type::Function(_, right_parameters, right_result),
            ) => {
                self.unify_pairwise(&left_parameters, &right_parameters, span)?;
                self.unify(&left_result, &right_result, span)
            }
            (Type::Ref(_, left), Type::Ref(_, right))
            | (Type::Mut(_, left), Type::Mut(_, right)) => self.unify(&left, &right, span),
            (left, right) => self.unify_rigid(&left, &right, span),
        }
    }

    fn unify_rigid(&mut self, left: &Type, right: &Type, span: Span) -> Result<(), UnifyError> {
        let substitution = Substitution::new(self.variables);
        let pair = ProjectedPair::new(substitution, self.projections, [left, right]);
        if let Some([left, right]) = pair.normalized() {
            return self.unify(&left, &right, span);
        }
        if pair.awaits_shared_owner() {
            self.equate_later([left, right], span);
            return Ok(());
        }
        match (left, right) {
            (Type::Named(left, left_arguments), Type::Named(right, right_arguments))
                if left == right =>
            {
                self.unify_pairwise(left_arguments, right_arguments, span)
            }
            _ if left == right => Ok(()),
            _ => {
                let sides = pair.projected_first().ok_or(UnifyError::Mismatch)?;
                self.equate_later(sides, span);
                Ok(())
            }
        }
    }

    fn equate_later(&mut self, [projected, other]: [&Type; 2], span: Span) {
        self.postponed.equate_later(DeferredEquality {
            projected: projected.clone(),
            other: other.clone(),
            span,
        });
    }

    fn unify_pairwise(
        &mut self,
        left: &[Type],
        right: &[Type],
        span: Span,
    ) -> Result<(), UnifyError> {
        if left.len() != right.len() {
            return Err(UnifyError::Mismatch);
        }
        for (left_part, right_part) in left.iter().zip(right) {
            self.unify(left_part, right_part, span)?;
        }
        Ok(())
    }

    fn unify_vars(&mut self, from: TypeVar, into: TypeVar) -> Result<(), UnifyError> {
        if from == into {
            return Ok(());
        }
        let kept = self.variables.state(into).literal;
        let literal = self.variables.state(from).literal.merged(kept)?;
        let merged = self.variables.state_mut(from);
        let moved_bounds = std::mem::take(&mut merged.bounds);
        merged.link.bind(Type::Var(into));
        let representative = self.variables.state_mut(into);
        representative.literal = literal;
        representative.bounds.absorb(moved_bounds);
        Ok(())
    }

    fn bind_checked(&mut self, var: TypeVar, value: Type, span: Span) -> Result<(), UnifyError> {
        let substitution = Substitution::new(self.variables);
        if OccursCheck::new(var, |part: &Type| substitution.shallow(part)).finds_in(&value) {
            return Err(UnifyError::Infinite);
        }
        let state = self.variables.state_mut(var);
        state.literal.check(&value)?;
        for bound in state.bounds.as_slice() {
            self.postponed.require(Obligation {
                bound: bound.clone(),
                implementor: value.clone(),
                site: ObligationSite { span },
            });
        }
        state.link.bind(value);
        Ok(())
    }
}
