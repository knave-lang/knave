use std::cell::Cell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::link_sources::LinkSources;
use super::obligation_queue::{Obligation, ObligationQueue, ObligationSite};
use super::occurs_check::OccursCheck;
use super::projection::ProjectionTable;
use super::result_reopening::{DefaultedResult, ResultReopening};
use super::text_erasure::TextErasure;
use super::text_meet::TextMeet;
use super::ty::{Bound, GenericId, Type, TypeVar};
use crate::core::{BindingId, PrimitiveType};
use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiteralKind {
    Integer,
    Float,
}

impl LiteralKind {
    pub fn default_type(self) -> PrimitiveType {
        match self {
            LiteralKind::Float => PrimitiveType::F64,
            LiteralKind::Integer => PrimitiveType::I64,
        }
    }

    pub fn defaulting_to(default: PrimitiveType) -> Option<Self> {
        [Self::Integer, Self::Float]
            .into_iter()
            .find(|kind| kind.default_type() == default)
    }

    pub fn accepts(self, primitive: PrimitiveType) -> bool {
        match self {
            LiteralKind::Integer => primitive.is_integer() || primitive.is_float(),
            LiteralKind::Float => primitive.is_float(),
        }
    }

    fn merge(left: Option<LiteralKind>, right: Option<LiteralKind>) -> Option<LiteralKind> {
        match (left, right) {
            (Some(LiteralKind::Float), _) | (_, Some(LiteralKind::Float)) => {
                Some(LiteralKind::Float)
            }
            (Some(LiteralKind::Integer), _) | (_, Some(LiteralKind::Integer)) => {
                Some(LiteralKind::Integer)
            }
            (None, None) => None,
        }
    }
}

pub enum UnifyError {
    Mismatch,
    Infinite,
    NotNumeric,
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
    defaulted_result: Option<DefaultedResult>,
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

    pub fn take_deferred(&mut self) -> Vec<DeferredEquality> {
        std::mem::take(&mut self.deferred)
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
        if !self.merge_keeps_defaulted_results(left, right) {
            return Err(UnifyError::Mismatch);
        }
        self.merge_vars(left, right);
        Ok(())
    }

    fn merge_keeps_defaulted_results(&self, left: TypeVar, right: TypeVar) -> bool {
        let (left, right) = (&self.vars[left.index()], &self.vars[right.index()]);
        let Some(merged) = LiteralKind::merge(left.literal, right.literal) else {
            return true;
        };
        [left.defaulted_result, right.defaulted_result]
            .into_iter()
            .flatten()
            .all(|result| merged.default_type() == result.default)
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
            defaulted_result: None,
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
        let defaulted_result = self.vars[into.index()].defaulted_result;
        self.vars[into.index()].defaulted_result =
            defaulted_result.or(self.vars[from.index()].defaulted_result);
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
        if let Some(result) = state.defaulted_result {
            return (*value == Type::Primitive(result.default))
                .then_some(())
                .ok_or(UnifyError::Mismatch);
        }
        match (state.literal, value) {
            (None, _) | (Some(_), Type::Generic(_)) => Ok(()),
            (Some(literal), Type::Primitive(primitive)) if literal.accepts(*primitive) => Ok(()),
            (Some(_), _) => Err(UnifyError::NotNumeric),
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

impl ResultReopening for Unifier {
    fn reopen_defaulted_result(&mut self, function_type: Type, function: BindingId) -> Type {
        let Type::Function(kind, parameters, result) = function_type else {
            return function_type;
        };
        let Type::Primitive(default) = *result else {
            return Type::Function(kind, parameters, result);
        };
        let Some(literal) = LiteralKind::defaulting_to(default) else {
            return Type::Function(kind, parameters, result);
        };
        let reopened = self.fresh_literal(literal);
        if let Type::Var(var) = reopened {
            self.note_defaulted_result(var, DefaultedResult { function, default });
        }
        Type::Function(kind, parameters, Box::new(reopened))
    }

    fn note_defaulted_result(&mut self, var: TypeVar, result: DefaultedResult) {
        self.vars[var.index()].defaulted_result = Some(result);
    }

    fn defaulted_result(&self, var: TypeVar) -> Option<DefaultedResult> {
        self.vars[var.index()].defaulted_result
    }
}

#[cfg(test)]
mod tests {
    use super::{LiteralKind, Unifier, UnifyError};
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::result_reopening::ResultReopening;
    use crate::types::ty::{Bound, Type, TypeVar};

    struct MergedBoundsFixture {
        unifier: Unifier,
        merged: TypeVar,
        representative: Type,
    }

    impl MergedBoundsFixture {
        const CLONE: BindingId = BindingId::from_index(3);

        fn merged_into_another() -> Self {
            let mut unifier = Unifier::default();
            let Type::Var(merged) = unifier.fresh() else {
                panic!("a fresh type is a variable");
            };
            unifier.add_bound(merged, Bound::plain(Self::CLONE));
            let representative = unifier.fresh();
            let unified = unifier.unify(&Type::Var(merged), &representative, ReopenFixture::span());
            assert!(unified.is_ok(), "two variables always merge");
            Self {
                unifier,
                merged,
                representative,
            }
        }

        fn bind_representative(&mut self, value: PrimitiveType) {
            let bound = self.unifier.unify(
                &self.representative,
                &Type::Primitive(value),
                ReopenFixture::span(),
            );
            assert!(bound.is_ok(), "an open variable takes a type");
        }

        fn bounds_of_merged(&self) -> Vec<Bound> {
            self.unifier.bounds(self.merged).to_vec()
        }
    }

    struct ReopenFixture {
        unifier: Unifier,
    }

    impl ReopenFixture {
        const ZERO: BindingId = BindingId::from_index(1);
        const NAMED: BindingId = BindingId::from_index(2);

        fn new() -> Self {
            Self {
                unifier: Unifier::default(),
            }
        }

        fn returning(result: Type) -> Type {
            Type::Function(ClosureKind::Fn, Vec::new(), Box::new(result))
        }

        fn primitive(primitive: PrimitiveType) -> Type {
            Type::Primitive(primitive)
        }

        fn reopen(&mut self, function_type: Type) -> Type {
            self.unifier
                .reopen_defaulted_result(function_type, Self::ZERO)
        }

        fn reopened_result(&mut self, default: PrimitiveType) -> Type {
            let Type::Function(_, _, result) =
                self.reopen(Self::returning(Self::primitive(default)))
            else {
                panic!("a function type stays a function type");
            };
            *result
        }

        fn unify(&mut self, expected: &Type, found: PrimitiveType) -> Result<(), UnifyError> {
            (self.unifier).unify(expected, &Self::primitive(found), Self::span())
        }

        fn merge(&mut self, from: &Type, into: &Type) {
            let merged = self.unifier.unify(from, into, Self::span());
            assert!(merged.is_ok(), "two variables always merge");
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..1)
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
    fn a_type_that_is_no_function_stays_as_it_is() {
        let mut fixture = ReopenFixture::new();
        let integer = ReopenFixture::primitive(PrimitiveType::I64);
        assert_eq!(fixture.reopen(integer.clone()), integer);
    }

    #[test]
    fn a_result_with_no_literal_default_stays_as_it_is() {
        let mut fixture = ReopenFixture::new();
        let returning_bool = ReopenFixture::returning(Type::bool());
        assert_eq!(fixture.reopen(returning_bool.clone()), returning_bool);
    }

    #[test]
    fn a_result_that_is_no_primitive_stays_as_it_is() {
        let mut fixture = ReopenFixture::new();
        let named = Type::Named(ReopenFixture::NAMED, Vec::new());
        let returning_named = ReopenFixture::returning(named);
        assert_eq!(fixture.reopen(returning_named.clone()), returning_named);
    }

    #[test]
    fn a_reopened_result_takes_its_default() {
        let mut fixture = ReopenFixture::new();
        let result = fixture.reopened_result(PrimitiveType::I64);
        assert!(fixture.unify(&result, PrimitiveType::I64).is_ok());
    }

    #[test]
    fn a_reopened_result_refuses_another_number_type() {
        let mut fixture = ReopenFixture::new();
        let result = fixture.reopened_result(PrimitiveType::I64);
        let unified = fixture.unify(&result, PrimitiveType::I32);
        assert!(matches!(unified, Err(UnifyError::Mismatch)));
    }

    #[test]
    fn a_variable_merged_with_a_reopened_result_refuses_another_number_type() {
        let mut fixture = ReopenFixture::new();
        let result = fixture.reopened_result(PrimitiveType::I64);
        let merged = fixture.unifier.fresh();
        fixture.merge(&result, &merged);
        let unified = fixture.unify(&merged, PrimitiveType::I32);
        assert!(matches!(unified, Err(UnifyError::Mismatch)));
    }

    #[test]
    fn a_reopened_integer_result_refuses_a_float_literal() {
        let mut fixture = ReopenFixture::new();
        let result = fixture.reopened_result(PrimitiveType::I64);
        let float = fixture.unifier.fresh_literal(LiteralKind::Float);
        let unified = fixture
            .unifier
            .unify(&result, &float, ReopenFixture::span());
        assert!(matches!(unified, Err(UnifyError::Mismatch)));
    }

    #[test]
    fn a_reopened_result_names_its_function() {
        let mut fixture = ReopenFixture::new();
        let Type::Var(var) = fixture.reopened_result(PrimitiveType::F64) else {
            panic!("a reopened result is a variable");
        };
        let reopened = fixture
            .unifier
            .defaulted_result(var)
            .map(|result| result.function);
        assert_eq!(reopened, Some(ReopenFixture::ZERO));
    }

    #[test]
    fn unified_variables_take_the_type_of_either() {
        let mut unifier = Unifier::default();
        let (first, second) = (unifier.fresh(), unifier.fresh());
        let span = ReopenFixture::span();
        assert!(unifier.unify(&first, &second, span).is_ok());
        assert!(unifier.unify(&first, &Type::bool(), span).is_ok());
        assert_eq!(unifier.resolve(&second), Type::bool());
    }
}
