use std::cell::Cell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::link_sources::LinkSources;
pub use super::literal_kind::LiteralKind;
use super::obligations::{Obligation, ObligationQueue, ObligationSite};
use super::occurs_check::OccursCheck;
use super::projection::ProjectionTable;
use super::text_erasure::TextErasure;
use super::text_meet::TextMeet;
use super::ty::{Bound, GenericId, Type, TypeVar};
use crate::core::BindingId;
use crate::source::Span;

pub enum UnifyError {
    Mismatch,
    Infinite,
    RefusedByLiteral,
}

pub struct DeferredEquality {
    pub projected: Type,
    pub other: Type,
    pub span: Span,
}

#[derive(Default)]
struct VarState {
    binding: Option<Type>,
    shortcut: Cell<Option<TypeVar>>,
    literal: Option<LiteralKind>,
    bounds: Vec<Bound>,
}

#[derive(Default)]
pub struct Unifier {
    vars: Vec<VarState>,
    obligations: ObligationQueue,
    generic_bounds: FxHashMap<GenericId, Vec<Bound>>,
    projections: Rc<ProjectionTable>,
    deferred: Vec<DeferredEquality>,
    text_erasure: TextErasure,
}

impl Unifier {
    pub fn adopt_projections(&mut self, projections: Rc<ProjectionTable>) {
        self.projections = projections;
    }

    pub fn deferred_equalities(&mut self) -> &mut Vec<DeferredEquality> {
        &mut self.deferred
    }

    pub fn fresh(&mut self) -> Type {
        self.fresh_with(None, Vec::new())
    }

    pub fn fresh_literal(&mut self, kind: LiteralKind) -> Type {
        self.fresh_with(Some(kind), Vec::new())
    }

    pub fn register_generic(&mut self, generic: GenericId, bounds: Vec<Bound>) {
        self.generic_bounds.insert(generic, bounds);
    }

    pub fn generic_bounds(&self, generic: GenericId) -> &[Bound] {
        self.generic_bounds
            .get(&generic)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn literal_kind(&self, var: TypeVar) -> Option<LiteralKind> {
        self.vars[var.index()].literal
    }

    pub fn bounds(&self, var: TypeVar) -> &[Bound] {
        &self.vars[self.last_var(var).index()].bounds
    }

    pub fn add_bound(&mut self, var: TypeVar, bound: Bound) {
        let bounds = &mut self.vars[var.index()].bounds;
        match bounds.iter_mut().find(|known| **known == bound) {
            Some(known) => known.origins.inherit(bound.origins.as_slice()),
            None => bounds.push(bound),
        }
    }

    pub fn bind(&mut self, var: TypeVar, value: Type) {
        self.vars[var.index()].binding = Some(value);
    }

    pub fn obligations(&mut self) -> &mut ObligationQueue {
        &mut self.obligations
    }

    pub fn resolve_bound(&self, bound: &Bound) -> Bound {
        Bound {
            binding: bound.binding,
            argument: bound
                .argument
                .as_ref()
                .map(|argument| self.resolve(argument)),
            origins: bound.origins.clone(),
        }
    }

    pub fn resolve(&self, value: &Type) -> Type {
        match self.shallow(value) {
            Type::Named(binding, arguments) => Type::Named(binding, self.resolve_all(&arguments)),
            Type::Function(kind, parameters, result) => Type::Function(
                kind,
                self.resolve_all(&parameters),
                Box::new(self.resolve(&result)),
            ),
            Type::Ref(lifetime, inner) => Type::Ref(lifetime, Box::new(self.resolve(&inner))),
            Type::Mut(lifetime, inner) => Type::Mut(lifetime, Box::new(self.resolve(&inner))),
            other => other,
        }
    }

    fn resolve_all(&self, values: &[Type]) -> Vec<Type> {
        values.iter().map(|value| self.resolve(value)).collect()
    }

    pub fn shallow(&self, value: &Type) -> Type {
        let Type::Var(start) = value else {
            return value.clone();
        };
        let last = self.last_var(*start);
        self.shorten_chain(*start, last);
        match &self.vars[last.index()].binding {
            Some(bound) => bound.clone(),
            None => Type::Var(last),
        }
    }

    fn last_var(&self, start: TypeVar) -> TypeVar {
        let mut current = start;
        while let Some(next) = self.next_var(current) {
            current = next;
        }
        current
    }

    fn shorten_chain(&self, start: TypeVar, last: TypeVar) {
        let mut current = start;
        while let Some(next) = self.next_var(current).filter(|_| current != last) {
            self.vars[current.index()].shortcut.set(Some(last));
            current = next;
        }
    }

    fn next_var(&self, var: TypeVar) -> Option<TypeVar> {
        let state = &self.vars[var.index()];
        state.shortcut.get().or(match &state.binding {
            Some(Type::Var(next)) => Some(*next),
            _ => None,
        })
    }

    pub fn unify_erasing_text(
        &mut self,
        expected: &Type,
        found: &Type,
        span: Span,
    ) -> Result<TextMeet, UnifyError> {
        self.text_erasure.begin();
        let unified = self.unify(expected, found, span);
        let meet = self.text_erasure.finish();
        unified.map(|()| meet)
    }

    pub fn unify(&mut self, expected: &Type, found: &Type, span: Span) -> Result<(), UnifyError> {
        let (expected, found) = (self.shallow(expected), self.shallow(found));
        let shallow = |candidate: &Type| self.shallow(candidate);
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
            ) => self.unify_functions(
                &left_parameters,
                &left_result,
                &right_parameters,
                &right_result,
                span,
            ),
            (Type::Ref(_, left), Type::Ref(_, right))
            | (Type::Mut(_, left), Type::Mut(_, right)) => self.unify(&left, &right, span),
            (left, right) => self.unify_rigid(&left, &right, span),
        }
    }

    fn unify_rigid(&mut self, left: &Type, right: &Type, span: Span) -> Result<(), UnifyError> {
        if let Some((left, right)) = self.normalized_pair(left, right) {
            return self.unify(&left, &right, span);
        }
        match (left, right) {
            (Type::Named(projection, _), Type::Named(other, _))
                if projection == other && self.awaits_shared_owner(*projection, left, right) =>
            {
                self.defer_once(left, right, span);
                Ok(())
            }
            (Type::Named(left, left_arguments), Type::Named(right, right_arguments))
                if left == right =>
            {
                self.unify_pairwise(left_arguments, right_arguments, span)
            }
            _ if left == right => Ok(()),
            _ => self.defer_projection(left, right, span),
        }
    }

    fn normalized_pair(&self, left: &Type, right: &Type) -> Option<(Type, Type)> {
        if self.is_open_pair(left, right) && self.shares_rigid_head(left, right) {
            return None;
        }
        match (self.normalized(left), self.normalized(right)) {
            (None, None) => None,
            (normalized_left, normalized_right) => Some((
                normalized_left.unwrap_or_else(|| left.clone()),
                normalized_right.unwrap_or_else(|| right.clone()),
            )),
        }
    }

    fn awaits_shared_owner(&self, projection: BindingId, left: &Type, right: &Type) -> bool {
        self.projections.is_projection(projection) && self.is_open_pair(left, right)
    }

    fn is_open_pair(&self, left: &Type, right: &Type) -> bool {
        self.resolve(left).has_vars() || self.resolve(right).has_vars()
    }

    fn shares_rigid_head(&self, left: &Type, right: &Type) -> bool {
        let projected =
            matches!(left, Type::Named(binding, _) if self.projections.is_projection(*binding));
        left.shares_head_with(right) && !projected
    }

    fn normalized(&self, value: &Type) -> Option<Type> {
        self.projections.normalize(&self.resolve(value))
    }

    fn defer_projection(
        &mut self,
        left: &Type,
        right: &Type,
        span: Span,
    ) -> Result<(), UnifyError> {
        let (projected, other) = if self.awaits_owner(left, right) {
            (left, right)
        } else if self.awaits_owner(right, left) {
            (right, left)
        } else {
            return Err(UnifyError::Mismatch);
        };
        self.defer_once(projected, other, span);
        Ok(())
    }

    fn defer_once(&mut self, projected: &Type, other: &Type, span: Span) {
        let known = self.deferred.iter().any(|deferred| {
            deferred.projected == *projected && deferred.other == *other && deferred.span == span
        });
        if !known {
            self.deferred.push(DeferredEquality {
                projected: projected.clone(),
                other: other.clone(),
                span,
            });
        }
    }

    fn awaits_owner(&self, projected: &Type, other: &Type) -> bool {
        self.projections
            .awaits_owner(&self.resolve(projected), &self.resolve(other))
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

    fn unify_vars(&mut self, left: TypeVar, right: TypeVar) -> Result<(), UnifyError> {
        if left == right {
            return Ok(());
        }
        if !self.merge_keeps_literals(left, right) {
            return Err(UnifyError::Mismatch);
        }
        self.merge_vars(left, right);
        Ok(())
    }

    fn merge_keeps_literals(&self, left: TypeVar, right: TypeVar) -> bool {
        let (left, right) = (&self.vars[left.index()], &self.vars[right.index()]);
        let has_no_literal = left.literal.is_none() && right.literal.is_none();
        has_no_literal || LiteralKind::merge(left.literal, right.literal).is_some()
    }

    fn unify_functions(
        &mut self,
        left: &[Type],
        left_result: &Type,
        right: &[Type],
        right_result: &Type,
        span: Span,
    ) -> Result<(), UnifyError> {
        self.unify_pairwise(left, right, span)?;
        self.unify(left_result, right_result, span)
    }

    fn fresh_with(&mut self, literal: Option<LiteralKind>, bounds: Vec<Bound>) -> Type {
        let var = TypeVar::new(self.vars.len());
        self.vars.push(VarState {
            binding: None,
            shortcut: Cell::new(None),
            literal,
            bounds,
        });
        Type::Var(var)
    }

    fn merge_vars(&mut self, from: TypeVar, into: TypeVar) {
        let moved_bounds = std::mem::take(&mut self.vars[from.index()].bounds);
        let literal = LiteralKind::merge(
            self.vars[from.index()].literal,
            self.vars[into.index()].literal,
        );
        self.vars[into.index()].literal = literal;
        moved_bounds
            .into_iter()
            .for_each(|bound| self.add_bound(into, bound));
        self.bind(from, Type::Var(into));
    }

    fn bind_checked(&mut self, var: TypeVar, value: Type, span: Span) -> Result<(), UnifyError> {
        if OccursCheck::new(var, |part: &Type| self.shallow(part)).finds_in(&value) {
            return Err(UnifyError::Infinite);
        }
        self.check_literal(var, &value)?;
        for bound in self.vars[var.index()].bounds.clone() {
            self.obligations.defer(Obligation {
                bound,
                implementor: value.clone(),
                site: ObligationSite { span },
            });
        }
        self.bind(var, value);
        Ok(())
    }

    fn check_literal(&self, var: TypeVar, value: &Type) -> Result<(), UnifyError> {
        let state = &self.vars[var.index()];
        match (state.literal, value) {
            (None, _) | (Some(_), Type::Generic(_)) => Ok(()),
            (Some(literal), value) if literal.accepts(value) => Ok(()),
            (Some(_), _) => Err(UnifyError::RefusedByLiteral),
        }
    }
}

impl From<Rc<ProjectionTable>> for Unifier {
    fn from(projections: Rc<ProjectionTable>) -> Self {
        Self {
            projections,
            ..Self::default()
        }
    }
}

impl LinkSources for Unifier {
    fn variable_bounds(&self) -> impl Iterator<Item = (Type, &Bound)> {
        let variables = self.vars.iter().enumerate();
        variables.flat_map(|(index, state)| {
            let bounds = state.bounds.iter();
            bounds.map(move |bound| (Type::Var(TypeVar::new(index)), bound))
        })
    }

    fn open_equalities(&self) -> impl Iterator<Item = [&Type; 2]> {
        let deferred = self.deferred.iter();
        deferred.map(|equality| [&equality.projected, &equality.other])
    }
}

#[cfg(test)]
mod tests {
    use super::{LiteralKind, Unifier, UnifyError};
    use crate::core::{BindingId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::ty::{Bound, Type, TypeVar};

    struct MergedBoundsFixture {
        unifier: Unifier,
        merged: TypeVar,
        representative: Type,
    }

    impl MergedBoundsFixture {
        const CLONE: BindingId = BindingId::from_index(3);

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }

        fn merged_into_another() -> Self {
            let mut unifier = Unifier::default();
            let Type::Var(merged) = unifier.fresh() else {
                panic!("a fresh type is a variable");
            };
            unifier.add_bound(merged, Bound::plain(Self::CLONE));
            let representative = unifier.fresh();
            let unified = unifier.unify(&Type::Var(merged), &representative, Self::span());
            assert!(unified.is_ok(), "two variables always merge");
            Self {
                unifier,
                merged,
                representative,
            }
        }

        fn bind_representative(&mut self, value: PrimitiveType) {
            let bound =
                self.unifier
                    .unify(&self.representative, &Type::Primitive(value), Self::span());
            assert!(bound.is_ok(), "an open variable takes a type");
        }

        fn bounds_of_merged(&self) -> Vec<Bound> {
            self.unifier.bounds(self.merged).to_vec()
        }
    }

    #[test]
    fn a_merged_variable_reads_the_bounds_it_moved() {
        let fixture = MergedBoundsFixture::merged_into_another();
        let clone = Bound::plain(MergedBoundsFixture::CLONE);
        assert_eq!(fixture.bounds_of_merged(), [clone]);
    }

    #[test]
    fn a_merged_variable_keeps_its_bounds_after_the_merge_takes_a_type() {
        let mut fixture = MergedBoundsFixture::merged_into_another();
        fixture.bind_representative(PrimitiveType::I64);
        let clone = Bound::plain(MergedBoundsFixture::CLONE);
        assert_eq!(fixture.bounds_of_merged(), [clone]);
    }

    #[test]
    fn unified_variables_take_the_type_of_either() {
        let mut unifier = Unifier::default();
        let (first, second) = (unifier.fresh(), unifier.fresh());
        let span = MergedBoundsFixture::span();
        assert!(unifier.unify(&first, &second, span).is_ok());
        assert!(unifier.unify(&first, &Type::bool(), span).is_ok());
        assert_eq!(unifier.resolve(&second), Type::bool());
    }

    #[test]
    fn an_integer_literal_merges_with_a_float_literal_in_either_order() {
        for (first, second) in [
            (LiteralKind::Integer, LiteralKind::Float),
            (LiteralKind::Float, LiteralKind::Integer),
        ] {
            let mut unifier = Unifier::default();
            let (first, second) = (unifier.fresh_literal(first), unifier.fresh_literal(second));
            let unified = unifier.unify(&first, &second, MergedBoundsFixture::span());
            assert!(unified.is_ok(), "two number literals always merge");
            let Type::Var(merged) = unifier.shallow(&first) else {
                panic!("a merged literal is a variable");
            };
            assert_eq!(unifier.literal_kind(merged), Some(LiteralKind::Float));
        }
    }

    #[test]
    fn a_literal_merges_with_a_plain_variable_and_with_no_literal_of_another_kind() {
        let mut unifier = Unifier::default();
        let (plain, integer) = (unifier.fresh(), unifier.fresh_literal(LiteralKind::Integer));
        let text = unifier.fresh_literal(LiteralKind::Text);
        let span = MergedBoundsFixture::span();
        assert!(unifier.unify(&plain, &integer, span).is_ok());
        let refused = unifier.unify(&plain, &text, span);
        assert!(matches!(refused, Err(UnifyError::Mismatch)));
    }
}
