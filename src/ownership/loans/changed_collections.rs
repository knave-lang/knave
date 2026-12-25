use rustc_hash::FxHashSet;

use super::body_walk::BodyWalk;
use super::certain_holdings::CertainHoldings;
use super::checked_body::CheckedBody;
use super::escaping_loans::EscapingLoans;
use super::every_borrow_kept::EveryBorrowKept;
use super::every_tie::EveryTie;
use super::function_check::CheckRules;
use super::walk_rules::WalkRules;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub struct ChangedCollections<'c> {
    rules: CheckRules<'c>,
    holders: FxHashSet<BindingId>,
}

impl<'c> ChangedCollections<'c> {
    pub fn new(rules: CheckRules<'c>, holders: FxHashSet<BindingId>) -> Self {
        Self { rules, holders }
    }

    pub fn returned_borrows(&self, body: &CheckedBody<'c>) -> Vec<Diagnostic> {
        if self.holders.is_empty() {
            return Vec::new();
        }
        let ties = EveryTie::new(self.rules.walk.loans().ties().of_results());
        let holdings = CertainHoldings::new(self.rules.program, &ties, &EveryBorrowKept);
        self.returned_by(body, &WalkRules::holding(self.rules.program, holdings))
    }

    fn returned_by(&self, body: &CheckedBody<'c>, walk: &WalkRules<'_>) -> Vec<Diagnostic> {
        let facts = BodyWalk::new(walk).walk(body.lambda());
        let mut returned = EscapingLoans::new(
            &facts,
            body.owned_values(),
            body.dropped_temporaries(self.rules.constants),
        )
        .lent_by(&self.holders)
        .of_places(self.rules.labeled);
        for closure in facts.closures() {
            returned.extend(self.returned_by(&body.closure(closure.lambda()), walk));
        }
        returned
    }
}
