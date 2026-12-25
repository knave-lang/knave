use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::checked_body::CheckedBody;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_report::LoanReport;
use super::stored_loans::StoredLoans;
use super::walk_rules::WalkRules;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub struct CheckRules<'c> {
    pub program: &'c TypedProgram,
    pub walk: &'c WalkRules<'c>,
    pub constants: PromotedConstants<'c>,
    pub labeled: &'c LabeledSpans,
}

pub struct FunctionCheck<'c> {
    rules: CheckRules<'c>,
    report: LoanReport,
    returns_a_borrow: bool,
    stored: StoredLoans<'c>,
}

impl<'c> FunctionCheck<'c> {
    pub fn new(rules: CheckRules<'c>) -> Self {
        Self {
            rules,
            report: LoanReport::default(),
            returns_a_borrow: false,
            stored: StoredLoans::default(),
        }
    }

    pub fn check(&mut self, body: &CheckedBody<'c>) {
        let facts = BodyWalk::new(self.rules.walk).walk(body.lambda());
        self.report.conflicts.extend(self.conflicts(&facts));
        let escaping = EscapingLoans::new(
            &facts,
            body.owned_values(),
            body.dropped_temporaries(self.rules.constants),
        );
        let returned = escaping.of_places(self.rules.labeled);
        self.returns_a_borrow |= !returned.is_empty();
        self.report.conflicts.extend(returned);
        self.report
            .escaped_temporaries
            .extend(escaping.of_temporaries());
        self.stored.add(body.owned_values(), facts.stores());
        for closure in facts.closures() {
            self.check(&body.closure(closure.lambda()));
        }
    }

    pub fn changed_collections(&self) -> FxHashSet<BindingId> {
        if self.returns_a_borrow {
            FxHashSet::default()
        } else {
            self.stored.holders()
        }
    }

    pub fn into_report(self) -> LoanReport {
        self.report
    }

    fn conflicts(&self, facts: &BodyFacts<'_>) -> Vec<Diagnostic> {
        let mut pairs = FxHashSet::default();
        facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(self.rules.labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| conflict.diagnostic(&self.rules.program.bindings))
            .collect()
    }
}
