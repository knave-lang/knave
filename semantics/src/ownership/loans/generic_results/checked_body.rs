use crate::ownership::loans::body_facts::BodyFacts;
use crate::ownership::loans::loan_conflict::LoanConflict;

pub struct CheckedBody<'w> {
    facts: BodyFacts<'w>,
    with_generic_results: Option<BodyFacts<'w>>,
}

impl<'w> CheckedBody<'w> {
    pub fn new(facts: BodyFacts<'w>, with_generic_results: Option<BodyFacts<'w>>) -> Self {
        Self {
            facts,
            with_generic_results,
        }
    }

    pub fn facts(&self) -> &BodyFacts<'w> {
        &self.facts
    }

    pub fn conflicts(&self) -> Vec<LoanConflict<'_>> {
        self.facts.conflicts()
    }

    pub fn conflicts_of_generic_results(&self) -> Vec<LoanConflict<'_>> {
        (self.with_generic_results.iter())
            .flat_map(BodyFacts::conflicts)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::body_loans::BodyLoans;
    use crate::types::InstantiationReport;

    struct ChangedNumbers;

    impl ChangedNumbers {
        fn are_lent_to(value: &str) -> bool {
            let mut source = LambdaSource::new(&format!(
                "(defn same (a) a)
                 (defn main ()
                   (println (same 1))
                   (local change! (fn ()
                   (local numbers (vec 1))
                   (local count (same (fn () (len numbers))))
                   (local nested (same (fn () (pair 1 (some (fn () (len numbers)))))))
                   (local held (same (some (fn () (len numbers)))))
                   (local taken {value})
                   (push! numbers 2)
                   (println (len (vec taken)))))
                   (change!))"
            ));
            OwnershipChecker::waived(source.program_mut(), &InstantiationReport::default());
            let loans = BodyLoans::new(source.program());
            let body = loans.checked(source.lambda("change!"));
            !body.conflicts_of_generic_results().is_empty()
        }
    }

    #[test]
    fn a_closure_taken_out_of_a_generic_result_keeps_its_loan() {
        for value in ["count", "held", "(unwrap held)"] {
            assert!(ChangedNumbers::are_lent_to(value), "{value}");
        }
    }

    #[test]
    fn a_value_whose_type_shows_no_closure_keeps_no_loan() {
        for value in [
            "(nested)",
            "(match (ref held) ((some read) (some read)) (none none))",
        ] {
            assert!(!ChangedNumbers::are_lent_to(value), "{value}");
        }
    }
}
