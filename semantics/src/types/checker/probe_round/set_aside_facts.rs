use std::mem;

use crate::diagnostic::Diagnostics;
use crate::types::checker::TypeChecker;
use crate::types::definition_outcomes::DefinitionOutcomes;
use crate::types::graph::Definition;
use crate::types::obligations::ObligationQueue;
use crate::types::unifier::DeferredEquality;

pub(super) struct SetAsideFacts {
    diagnostics: Diagnostics,
    obligations: ObligationQueue,
    equalities: Vec<DeferredEquality>,
    outcomes: DefinitionOutcomes,
    growth_requests: usize,
}

impl SetAsideFacts {
    pub(super) fn take(checker: &mut TypeChecker) -> Self {
        Self {
            diagnostics: mem::take(&mut checker.reports.diagnostics),
            obligations: mem::take(checker.unifier.postponed().obligations()),
            equalities: mem::take(checker.unifier.postponed().equalities()),
            outcomes: checker.schemes.outcomes.clone(),
            growth_requests: Self::growth_requests(checker),
        }
    }

    pub(super) fn fails_inside(&self, checker: &TypeChecker) -> bool {
        checker.reports.diagnostics.has_errors()
            && Self::growth_requests(checker) == self.growth_requests
    }

    pub(super) fn restore(self, checker: &mut TypeChecker, members: &[&Definition]) {
        checker.reports.diagnostics = self.diagnostics;
        *checker.unifier.postponed().obligations() = self.obligations;
        *checker.unifier.postponed().equalities() = self.equalities;
        checker.schemes.outcomes = self.outcomes;
        for member in members {
            Self::forget_body(checker, member);
        }
    }

    fn growth_requests(checker: &TypeChecker) -> usize {
        let deferred = &checker.deferred;
        deferred.unsettled_collections.len() + deferred.open_annotations.open_read_count()
    }

    fn forget_body(checker: &mut TypeChecker, member: &Definition) {
        let collected = &mut checker.collected;
        collected.checking_facts.vector_modes.forget(member.binding);
        collected.body_held_types.forget(member.binding);
        collected
            .literals
            .assumed_collections_mut()
            .forget(member.binding);
    }
}
