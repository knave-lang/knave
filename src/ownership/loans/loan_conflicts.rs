use rustc_hash::FxHashSet;

use super::checked_body::CheckedBody;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_rules::LoanRules;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedExprKind, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::new(program, ResultTies::new(program), EveryBorrowKept),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        let mut reported_spans = FxHashSet::default();
        self.user_functions()
            .flat_map(|function| self.body_conflicts(&function, labeled))
            .filter(|diagnostic| reported_spans.insert(diagnostic.primary().span()))
            .collect()
    }

    fn user_functions(&self) -> impl Iterator<Item = CheckedBody<'p>> + '_ {
        self.program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => {
                    Some(CheckedBody::of_function(definition.binding, lambda))
                }
                _ => None,
            })
    }

    fn body_conflicts(&self, body: &CheckedBody<'p>, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        let facts = body.facts(&self.rules);
        let mut pairs = FxHashSet::default();
        let mut diagnostics: Vec<Diagnostic> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| conflict.diagnostic(&self.program.bindings))
            .collect();
        diagnostics.extend(EscapingLoans::new(&facts, body.owned()).diagnostics(labeled));
        for closure in facts.closures() {
            let closure = CheckedBody::of_closure(closure.lambda());
            diagnostics.extend(self.body_conflicts(&closure, labeled));
        }
        diagnostics
    }
}
