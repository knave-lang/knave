mod defaulted_result;
mod deferred_equality;
mod literal_demand;
mod postponed;
mod projected_pair;
mod substitution;
mod unification_walk;
mod unify_error;
mod variable_bounds;
mod variable_link;
mod variable_state;
mod variable_table;

use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::link_sources::LinkSources;
pub use super::literal_kind::LiteralKind;
use super::obligations::ObligationQueue;
use super::projection::ProjectionTable;
use super::result_reopening::ResultReopening;
use super::text_meet::TextMeet;
use super::ty::{Bound, GenericId, Type, TypeVar};
use crate::core::BindingId;
use crate::source::Span;
pub use defaulted_result::DefaultedResult;
pub use deferred_equality::DeferredEquality;
use literal_demand::LiteralDemand;
use postponed::Postponed;
use substitution::Substitution;
use unification_walk::UnificationWalk;
pub use unify_error::UnifyError;
use variable_table::VariableTable;

#[derive(Default)]
pub struct Unifier {
    variables: VariableTable,
    postponed: Postponed,
    projections: Rc<ProjectionTable>,
    generic_bounds: FxHashMap<GenericId, Vec<Bound>>,
}

impl Unifier {
    pub fn adopt_projections(&mut self, projections: Rc<ProjectionTable>) {
        self.projections = projections;
    }

    pub fn deferred_equalities(&mut self) -> &mut Vec<DeferredEquality> {
        self.postponed.equalities()
    }

    pub fn obligations(&mut self) -> &mut ObligationQueue {
        self.postponed.obligations()
    }

    pub fn fresh(&mut self) -> Type {
        self.variables.fresh()
    }

    pub fn fresh_literal(&mut self, kind: LiteralKind) -> Type {
        self.variables.fresh_literal(kind)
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
        self.substitution().literal_kind(var)
    }

    pub fn bounds(&self, var: TypeVar) -> &[Bound] {
        self.substitution().bounds(var)
    }

    pub fn add_bound(&mut self, var: TypeVar, bound: Bound) {
        self.variables.state_mut(var).bounds.add(bound);
    }

    pub fn bind(&mut self, var: TypeVar, value: Type) {
        self.variables.state_mut(var).link.bind(value);
    }

    pub fn resolve_bound(&self, bound: &Bound) -> Bound {
        self.substitution().resolve_bound(bound)
    }

    pub fn resolve(&self, value: &Type) -> Type {
        self.substitution().resolve(value)
    }

    pub fn shallow(&self, value: &Type) -> Type {
        self.substitution().shallow(value)
    }

    pub fn unify(&mut self, expected: &Type, found: &Type, span: Span) -> Result<(), UnifyError> {
        self.walk().unify(expected, found, span)
    }

    pub fn unify_erasing_text(
        &mut self,
        expected: &Type,
        found: &Type,
        span: Span,
    ) -> Result<TextMeet, UnifyError> {
        self.walk().unify_erasing_text(expected, found, span)
    }

    fn substitution(&self) -> Substitution<'_> {
        Substitution::new(&self.variables)
    }

    fn walk(&mut self) -> UnificationWalk<'_> {
        UnificationWalk::new(&mut self.variables, &mut self.postponed, &self.projections)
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
        self.variables.states().flat_map(|(var, state)| {
            let bounds = state.bounds.as_slice().iter();
            bounds.map(move |bound| (Type::Var(var), bound))
        })
    }

    fn open_equalities(&self) -> impl Iterator<Item = [&Type; 2]> {
        let deferred = self.postponed.open_equalities().iter();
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
        self.variables.state_mut(var).literal = LiteralDemand::Result(result);
    }

    fn defaulted_result(&self, var: TypeVar) -> Option<DefaultedResult> {
        self.substitution().defaulted_result(var)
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

    #[test]
    fn an_integer_literal_merges_with_a_float_literal_in_either_order() {
        for (first, second) in [
            (LiteralKind::Integer, LiteralKind::Float),
            (LiteralKind::Float, LiteralKind::Integer),
        ] {
            let mut unifier = Unifier::default();
            let (first, second) = (unifier.fresh_literal(first), unifier.fresh_literal(second));
            let unified = unifier.unify(&first, &second, ReopenFixture::span());
            assert!(unified.is_ok(), "two number literals always merge");
            let Type::Var(merged) = unifier.shallow(&first) else {
                panic!("a merged literal is a variable");
            };
            assert_eq!(unifier.literal_kind(merged), Some(LiteralKind::Float));
        }
    }
}
