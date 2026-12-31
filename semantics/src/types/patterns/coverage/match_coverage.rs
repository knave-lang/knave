use super::coverage_verdict::CoverageVerdict;
use super::exhaustiveness::Exhaustiveness;
use super::missing_case_search::MissingCaseSearch;
use super::query::Query;
use super::unreachable_arm::UnreachableArm;
use super::usefulness::Usefulness;
use super::witness_text::WitnessText;
use crate::core::BindingArena;
use crate::source::Span;
use crate::types::patterns::coverage::{
    ConstructorCatalog, CoverPattern, PatternGuard, PatternMatrix,
};
use crate::types::{Type, TypedArm};

pub(in crate::types) struct MatchCoverage<'a> {
    bindings: &'a BindingArena,
    catalog: ConstructorCatalog<'a>,
    text: WitnessText<'a>,
}

impl<'a> MatchCoverage<'a> {
    pub(in crate::types) fn new(
        bindings: &'a BindingArena,
        catalog: ConstructorCatalog<'a>,
        text: WitnessText<'a>,
    ) -> Self {
        Self {
            bindings,
            catalog,
            text,
        }
    }

    pub(in crate::types) fn judge(&self, scrutinee: &Type, arms: &[TypedArm]) -> CoverageVerdict {
        let scrutinee = self.catalog.peeled(scrutinee);
        let usefulness = Usefulness::new(&self.catalog);
        let mut matrix = PatternMatrix::default();
        let mut unreachable_arms = Vec::new();
        for (position, arm) in arms.iter().enumerate() {
            let pattern = CoverPattern::of(&arm.pattern, self.bindings);
            if usefulness.is_useful(&matrix, Self::single_query(&pattern, &scrutinee)) {
                matrix.push(pattern);
            } else {
                unreachable_arms.push(UnreachableArm {
                    position,
                    pattern: arm.pattern.span,
                    covered_by: self.covering_arm(&arms[..position], &pattern, &scrutinee),
                });
            }
        }
        let exhaustiveness =
            match self.missing_case_verdict(&usefulness, &matrix, scrutinee.clone()) {
                Some(missing) => missing,
                None if self.is_exhaustive_without_guards(&usefulness, &scrutinee, arms) => {
                    Exhaustiveness::Complete
                }
                None => Exhaustiveness::OnlyWithGuards,
            };
        CoverageVerdict::new(unreachable_arms, exhaustiveness)
    }

    fn single_query<'q>(pattern: &'q CoverPattern, scrutinee: &'q Type) -> Query<'q> {
        Query::new(
            std::slice::from_ref(pattern),
            std::slice::from_ref(scrutinee),
        )
    }

    fn covering_arm(
        &self,
        previous: &[TypedArm],
        pattern: &CoverPattern,
        scrutinee: &Type,
    ) -> Option<Span> {
        let usefulness = Usefulness::new(&self.catalog);
        previous
            .iter()
            .find(|arm| {
                let earlier: PatternMatrix =
                    std::iter::once(CoverPattern::of(&arm.pattern, self.bindings)).collect();
                !usefulness.is_useful(&earlier, Self::single_query(pattern, scrutinee))
            })
            .map(|arm| arm.pattern.span)
    }

    fn missing_case_verdict(
        &self,
        usefulness: &Usefulness,
        matrix: &PatternMatrix,
        scrutinee: Type,
    ) -> Option<Exhaustiveness> {
        let wild = CoverPattern::wild();
        if !usefulness.is_useful(matrix, Self::single_query(&wild, &scrutinee)) {
            return None;
        }
        let cases = MissingCaseSearch::new(&self.catalog).missing_cases(matrix, &[scrutinee]);
        Some(Exhaustiveness::Missing {
            shown: cases
                .shown()
                .iter()
                .map(|row| self.text.show(&row[0]))
                .collect(),
            count: cases.count(),
        })
    }

    fn is_exhaustive_without_guards(
        &self,
        usefulness: &Usefulness,
        scrutinee: &Type,
        arms: &[TypedArm],
    ) -> bool {
        let unguarded: PatternMatrix = arms
            .iter()
            .filter(|arm| !PatternGuard::of(&arm.pattern).is_needed())
            .map(|arm| CoverPattern::of(&arm.pattern, self.bindings))
            .collect();
        !usefulness.is_useful(
            &unguarded,
            Self::single_query(&CoverPattern::wild(), scrutinee),
        )
    }
}
