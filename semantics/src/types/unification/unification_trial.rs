use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::result_reopening::ResultReopening;
use super::type_variables::TypeVariables;
use super::unifier::Unifier;
use crate::source::Span;
use crate::types::projection::ProjectionTable;
use crate::types::ty::{Type, TypeVar};

pub(in crate::types) struct UnificationTrial<'u> {
    unifier: &'u Unifier,
    projections: &'u Rc<ProjectionTable>,
}

impl<'u> UnificationTrial<'u> {
    pub(in crate::types) fn new(
        unifier: &'u Unifier,
        projections: &'u Rc<ProjectionTable>,
    ) -> Self {
        Self {
            unifier,
            projections,
        }
    }

    pub(in crate::types) fn accepts(&self, left: &Type, right: &Type, span: Span) -> bool {
        let mut copy = Unifier::from(Rc::clone(self.projections));
        let copied_variables = self.copy_variables([left, right], &mut copy);
        let copied = |side| {
            let resolved: Type = self.unifier.resolve(side);
            resolved.substitute_vars(&copied_variables)
        };
        copy.unify(&copied(left), &copied(right), span).is_ok()
    }

    fn copy_variables(&self, sides: [&Type; 2], copy: &mut Unifier) -> FxHashMap<TypeVar, Type> {
        (TypeVariables::new(self.unifier).free_in_each(sides))
            .into_iter()
            .map(|var| (var, self.copy_variable(var, copy)))
            .collect()
    }

    fn copy_variable(&self, var: TypeVar, copy: &mut Unifier) -> Type {
        let copied = match self.unifier.literal_kind(var) {
            Some(kind) => copy.fresh_literal(kind),
            None => copy.fresh(),
        };
        if let (Type::Var(copied), Some(result)) = (&copied, self.unifier.defaulted_result(var)) {
            copy.note_defaulted_result(*copied, result);
        }
        copied
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::UnificationTrial;
    use crate::core::{BindingId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::literal_kind::LiteralKind;
    use crate::types::projection::ProjectionTable;
    use crate::types::ty::Type;
    use crate::types::unification::{DefaultedResult, ResultReopening, Unifier};

    #[derive(Default)]
    struct TrialFixture {
        unifier: Unifier,
        projections: Rc<ProjectionTable>,
    }

    impl TrialFixture {
        const PAIR: BindingId = BindingId::from_index(0);
        const COUNT: BindingId = BindingId::from_index(1);
        const BYTE: Type = Type::Primitive(PrimitiveType::U8);

        fn accepts(&self, left: &Type, right: &Type) -> bool {
            let span = Span::new(SourceId::new(0), 0..1);
            UnificationTrial::new(&self.unifier, &self.projections).accepts(left, right, span)
        }

        fn pair(first: Type, second: Type) -> Type {
            Type::Named(Self::PAIR, vec![first, second])
        }

        fn defaulted_result(&mut self) -> Type {
            let result = self.unifier.fresh_literal(LiteralKind::Integer);
            if let Type::Var(var) = result {
                let defaulted = DefaultedResult {
                    function: Self::COUNT,
                    default: PrimitiveType::I64,
                };
                self.unifier.note_defaulted_result(var, defaulted);
            }
            result
        }
    }

    #[test]
    fn a_refused_trial_binds_no_variable() {
        let mut fixture = TrialFixture::default();
        let open = fixture.unifier.fresh_literal(LiteralKind::Integer);
        let left = TrialFixture::pair(open.clone(), Type::bool());
        let right = TrialFixture::pair(TrialFixture::BYTE, Type::unit());
        assert!(!fixture.accepts(&left, &right));
        assert!(fixture.unifier.resolve(&open) == open);
    }

    #[test]
    fn an_accepted_trial_binds_no_variable() {
        let mut fixture = TrialFixture::default();
        let open = fixture.unifier.fresh();
        assert!(fixture.accepts(&open, &Type::bool()));
        assert!(fixture.unifier.resolve(&open) == open);
    }

    #[test]
    fn one_variable_takes_one_type_in_a_trial() {
        let mut fixture = TrialFixture::default();
        let open = fixture.unifier.fresh();
        let left = TrialFixture::pair(open.clone(), open);
        let right = TrialFixture::pair(Type::bool(), Type::unit());
        assert!(!fixture.accepts(&left, &right));
    }

    #[test]
    fn a_literal_stays_a_number_in_a_trial() {
        let mut fixture = TrialFixture::default();
        let literal = fixture.unifier.fresh_literal(LiteralKind::Integer);
        assert!(fixture.accepts(&literal, &TrialFixture::BYTE));
        assert!(!fixture.accepts(&literal, &Type::bool()));
    }

    #[test]
    fn a_defaulted_result_keeps_its_default_in_a_trial() {
        let mut fixture = TrialFixture::default();
        let result = fixture.defaulted_result();
        assert!(fixture.accepts(&result, &Type::Primitive(PrimitiveType::I64)));
        assert!(!fixture.accepts(&result, &TrialFixture::BYTE));
    }
}
