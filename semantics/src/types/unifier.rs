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
use super::projection::ProjectionTable;
use super::text_meet::TextMeet;
use super::ty::{Bound, GenericId, Type};
use crate::source::Span;
pub use defaulted_result::DefaultedResult;
pub use deferred_equality::DeferredEquality;
pub(super) use literal_demand::LiteralDemand;
pub(super) use postponed::Postponed;
pub(super) use substitution::Substitution;
use unification_walk::UnificationWalk;
pub use unify_error::UnifyError;
pub(super) use variable_table::VariableTable;

#[derive(Default)]
pub struct Unifier {
    variables: VariableTable,
    postponed: Postponed,
    projections: Rc<ProjectionTable>,
    generic_bounds: FxHashMap<GenericId, Vec<Bound>>,
}

impl Unifier {
    pub(super) fn adopt_projections(&mut self, projections: Rc<ProjectionTable>) {
        self.projections = projections;
    }

    pub(super) fn substitution(&self) -> Substitution<'_> {
        Substitution::new(&self.variables)
    }

    pub(super) fn variables(&mut self) -> &mut VariableTable {
        &mut self.variables
    }

    pub(super) fn postponed(&mut self) -> &mut Postponed {
        &mut self.postponed
    }

    pub(super) fn unify(
        &mut self,
        expected: &Type,
        found: &Type,
        span: Span,
    ) -> Result<(), UnifyError> {
        self.walk().unify(expected, found, span)
    }

    pub(super) fn unify_erasing_text(
        &mut self,
        expected: &Type,
        found: &Type,
        span: Span,
    ) -> Result<TextMeet, UnifyError> {
        self.walk().unify_erasing_text(expected, found, span)
    }

    pub(super) fn register_generic(&mut self, generic: GenericId, bounds: Vec<Bound>) {
        self.generic_bounds.insert(generic, bounds);
    }

    pub(super) fn generic_bounds(&self, generic: GenericId) -> &[Bound] {
        self.generic_bounds
            .get(&generic)
            .map(Vec::as_slice)
            .unwrap_or_default()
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
            let Type::Var(merged) = unifier.variables().fresh() else {
                panic!("a fresh type is a variable");
            };
            unifier
                .variables()
                .state_mut(merged)
                .bounds
                .add(Bound::plain(Self::CLONE));
            let representative = unifier.variables().fresh();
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
            self.unifier.substitution().bounds(self.merged).to_vec()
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
            ResultReopening::new(self.unifier.variables()).reopen(function_type, Self::ZERO)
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
        let merged = fixture.unifier.variables().fresh();
        fixture.merge(&result, &merged);
        let unified = fixture.unify(&merged, PrimitiveType::I32);
        assert!(matches!(unified, Err(UnifyError::Mismatch)));
    }

    #[test]
    fn a_reopened_integer_result_refuses_a_float_literal() {
        let mut fixture = ReopenFixture::new();
        let result = fixture.reopened_result(PrimitiveType::I64);
        let float = fixture
            .unifier
            .variables()
            .fresh_literal(LiteralKind::Float);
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
            .substitution()
            .literal(var)
            .defaulted_result()
            .map(|result| result.function);
        assert_eq!(reopened, Some(ReopenFixture::ZERO));
    }

    #[test]
    fn unified_variables_take_the_type_of_either() {
        let mut unifier = Unifier::default();
        let (first, second) = (unifier.variables().fresh(), unifier.variables().fresh());
        let span = ReopenFixture::span();
        assert!(unifier.unify(&first, &second, span).is_ok());
        assert!(unifier.unify(&first, &Type::bool(), span).is_ok());
        assert_eq!(unifier.substitution().resolve(&second), Type::bool());
    }

    #[test]
    fn an_integer_literal_merges_with_a_float_literal_in_either_order() {
        for (first, second) in [
            (LiteralKind::Integer, LiteralKind::Float),
            (LiteralKind::Float, LiteralKind::Integer),
        ] {
            let mut unifier = Unifier::default();
            let (first, second) = (
                unifier.variables().fresh_literal(first),
                unifier.variables().fresh_literal(second),
            );
            let unified = unifier.unify(&first, &second, ReopenFixture::span());
            assert!(unified.is_ok(), "two number literals always merge");
            let Type::Var(merged) = unifier.substitution().shallow(&first) else {
                panic!("a merged literal is a variable");
            };
            assert_eq!(
                unifier.substitution().literal_kind(merged),
                Some(LiteralKind::Float)
            );
        }
    }
}
