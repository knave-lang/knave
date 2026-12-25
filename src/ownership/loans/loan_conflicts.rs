use rustc_hash::FxHashSet;

use super::changed_collections::ChangedCollections;
use super::checked_body::CheckedBody;
use super::function_check::{CheckRules, FunctionCheck};
use super::labeled_spans::LabeledSpans;
use super::loan_report::LoanReport;
use super::walk_rules::WalkRules;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: WalkRules<'p>,
    constants: PromotedConstants<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: WalkRules::of(program),
            constants: PromotedConstants::new(program),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanReport {
        let mut report = LoanReport::default();
        for lambda in self.user_functions() {
            report.extend(self.check_function(lambda, labeled));
        }
        let mut reported_spans = FxHashSet::default();
        report
            .conflicts
            .retain(|diagnostic| reported_spans.insert(diagnostic.primary().span()));
        report
    }

    fn user_functions(&self) -> impl Iterator<Item = &'p TypedLambda> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
    }

    fn check_function(&self, lambda: &'p TypedLambda, labeled: &LabeledSpans) -> LoanReport {
        let rules = CheckRules {
            program: self.program,
            walk: &self.rules,
            constants: self.constants,
            labeled,
        };
        let body = CheckedBody::function(lambda);
        let mut check = FunctionCheck::new(rules);
        check.check(&body);
        let changed = ChangedCollections::new(rules, check.changed_collections());
        let mut report = check.into_report();
        report.conflicts.extend(changed.returned_borrows(&body));
        report
    }
}
