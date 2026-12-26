use std::collections::BTreeSet;

use super::baseline_role::BaselineRole;
use super::change::Change;
use super::gated_counters::GatedCounters;
use super::growth_policy::GrowthPolicy;
use super::growth_policy::counter_gate::CounterGate;
use super::results::ResultSet;
use super::table::{GroupedCount, MarkdownTable};

pub struct CounterComparison<'a> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
    gate: CounterGate<'a>,
}

impl<'a> CounterComparison<'a> {
    const HEADER: [&'static str; 5] = ["Program", "Counter", "Before", "After", "Change"];

    pub fn new(baseline: &'a ResultSet, candidate: &'a ResultSet, accepted: Vec<String>) -> Self {
        Self {
            baseline,
            candidate,
            gate: CounterGate::new(baseline, candidate, accepted),
        }
    }

    pub fn report(&self, role: BaselineRole) -> String {
        format!("{}{}", self.rise_report(role), self.every_counter())
    }

    fn rise_report(&self, role: BaselineRole) -> String {
        if let Some(reason) = self.gate.unchecked_reason() {
            return role.no_counters(reason).to_string();
        }
        let missing = self.gate.missing();
        if !missing.is_empty() {
            return role.missing_counters(&missing);
        }
        let notes = self.gate.notes(role);
        if notes.is_empty() {
            return format!(
                "No program's {} rose more than {}.\n",
                GatedCounters::listed(),
                GrowthPolicy::COUNTERS.tolerance()
            );
        }
        let list: String = notes.iter().map(|note| format!("- {note}\n")).collect();
        format!(
            "These counters rose more than {}:\n\n{list}",
            GrowthPolicy::COUNTERS.tolerance()
        )
    }

    fn every_counter(&self) -> String {
        let changes = self.changes();
        if changes.is_empty() {
            return String::new();
        }
        let mut table = MarkdownTable::new(&Self::HEADER);
        changes.iter().for_each(|change| table.push(change.row()));
        format!(
            "\n<details><summary>Every counter of every program</summary>\n\n{table}\n</details>\n"
        )
    }

    fn changes(&self) -> Vec<CounterChange<'a>> {
        self.program_names()
            .into_iter()
            .flat_map(|program| self.changes_of(program))
            .collect()
    }

    fn program_names(&self) -> BTreeSet<&'a str> {
        [self.baseline, self.candidate]
            .into_iter()
            .flat_map(ResultSet::programs)
            .map(|result| result.program.as_str())
            .collect()
    }

    fn changes_of(&self, program: &'a str) -> Vec<CounterChange<'a>> {
        let counter_names: BTreeSet<&str> = [self.baseline, self.candidate]
            .into_iter()
            .filter_map(|results| results.find(program))
            .flat_map(|result| result.counters.keys().map(String::as_str))
            .collect();
        counter_names
            .into_iter()
            .map(|counter| CounterChange {
                program,
                counter,
                before: Self::value_of(self.baseline, program, counter),
                after: Self::value_of(self.candidate, program, counter),
            })
            .collect()
    }

    fn value_of(results: &ResultSet, program: &str, counter: &str) -> Option<u64> {
        results.find(program)?.counters.get(counter).copied()
    }
}

struct CounterChange<'a> {
    program: &'a str,
    counter: &'a str,
    before: Option<u64>,
    after: Option<u64>,
}

impl CounterChange<'_> {
    fn row(&self) -> Vec<String> {
        vec![
            self.program.to_string(),
            self.counter.to_string(),
            Self::count(self.before),
            Self::count(self.after),
            self.percent(),
        ]
    }

    fn count(value: Option<u64>) -> String {
        value
            .map(|value| GroupedCount::new(value).to_string())
            .unwrap_or_default()
    }

    fn percent(&self) -> String {
        match (self.before, self.after) {
            (Some(before), Some(after)) => Change::new(before, after).percent(),
            (None, _) => "not counted before".to_string(),
            (_, None) => "not counted after".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::results::{Counters, ProgramResult};

    struct CounterComparisonFixture;

    impl CounterComparisonFixture {
        fn results(counters: &[(&str, &str, u64)]) -> ResultSet {
            let programs: BTreeSet<&str> = counters.iter().map(|(program, ..)| *program).collect();
            let results = programs
                .into_iter()
                .map(|program| ProgramResult {
                    program: program.to_string(),
                    measurement: None,
                    counters: counters
                        .iter()
                        .filter(|(owner, ..)| *owner == program)
                        .map(|(_, counter, value)| (counter.to_string(), *value))
                        .collect::<Counters>(),
                })
                .collect();
            ResultSet::new(results)
        }

        fn report(baseline: &ResultSet, candidate: &ResultSet, accepted: &[&str]) -> String {
            let accepted = accepted.iter().map(|program| program.to_string()).collect();
            CounterComparison::new(baseline, candidate, accepted).report(BaselineRole::Gated)
        }

        fn informational_report(baseline: &ResultSet, candidate: &ResultSet) -> String {
            CounterComparison::new(baseline, candidate, Vec::new())
                .report(BaselineRole::Informational)
        }
    }

    #[test]
    fn lists_a_rise_named_by_no_trailer() {
        let before =
            CounterComparisonFixture::results(&[("warehouse", "allocator.peak_live_bytes", 1_000)]);
        let after =
            CounterComparisonFixture::results(&[("warehouse", "allocator.peak_live_bytes", 1_100)]);
        let report = CounterComparisonFixture::report(&before, &after, &[]);
        assert!(report.starts_with(
            "These counters rose more than 1%:\n\n\
             - `warehouse` `allocator.peak_live_bytes`: 1,000 to 1,100 (+10.00%), \
             and no `Counters-Accepted:` trailer names the program\n"
        ));
    }

    #[test]
    fn lists_a_rise_that_a_trailer_accepts() {
        let before =
            CounterComparisonFixture::results(&[("warehouse", "allocator.peak_live_bytes", 1_000)]);
        let after =
            CounterComparisonFixture::results(&[("warehouse", "allocator.peak_live_bytes", 1_100)]);
        let report = CounterComparisonFixture::report(&before, &after, &["warehouse"]);
        assert!(report.contains("and `Counters-Accepted:` names the program\n"));
    }

    #[test]
    fn says_in_one_line_that_no_gated_counter_rose() {
        let before = CounterComparisonFixture::results(&[
            ("warehouse", "allocator.allocated_bytes", 1_000),
            ("warehouse", "emit.emitted_expressions", 10),
        ]);
        let after = CounterComparisonFixture::results(&[
            ("warehouse", "allocator.allocated_bytes", 900),
            ("warehouse", "emit.emitted_expressions", 20),
        ]);
        let report = CounterComparisonFixture::report(&before, &after, &[]);
        assert!(report.starts_with(
            "No program's `allocator.allocated_bytes`, `allocator.allocations` or `allocator.peak_live_bytes` rose more than 1%.\n\n<details>"
        ));
    }

    #[test]
    fn tables_every_counter_with_its_change() {
        let before = CounterComparisonFixture::results(&[
            ("warehouse", "allocator.allocated_bytes", 1_000),
            ("warehouse", "allocator.allocations", 4),
        ]);
        let after = CounterComparisonFixture::results(&[
            ("warehouse", "allocator.allocated_bytes", 900),
            ("warehouse", "emit.emitted_expressions", 20),
        ]);
        let report = CounterComparisonFixture::report(&before, &after, &[]);
        assert!(report.contains("| Program | Counter | Before | After | Change |\n"));
        assert!(
            report.contains("| warehouse | allocator.allocated_bytes | 1,000 | 900 | -10.00% |\n")
        );
        assert!(
            report.contains("| warehouse | allocator.allocations | 4 |  | not counted after |\n")
        );
        assert!(
            report.contains(
                "| warehouse | emit.emitted_expressions |  | 20 | not counted before |\n"
            )
        );
    }

    #[test]
    fn says_that_a_base_without_counters_is_not_checked() {
        let before = ResultSet::new(vec![]);
        let after =
            CounterComparisonFixture::results(&[("warehouse", "allocator.allocated_bytes", 900)]);
        let report = CounterComparisonFixture::report(&before, &after, &[]);
        assert!(
            report.starts_with("The base has no counters, so no counter is checked for growth.\n")
        );
    }

    #[test]
    fn leaves_out_the_table_when_nothing_was_counted() {
        let empty = ResultSet::new(vec![]);
        assert_eq!(
            CounterComparisonFixture::report(&empty, &empty, &[]),
            "The base has no counters, so no counter is checked for growth.\n"
        );
    }

    #[test]
    fn names_each_gated_counter_that_the_candidate_lacks() {
        let before = CounterComparisonFixture::results(&[
            ("warehouse", "allocator.allocated_bytes", 1_000),
            ("warehouse", "allocator.allocations", 4),
        ]);
        let after = ResultSet::new(vec![ProgramResult {
            program: "warehouse".to_string(),
            measurement: None,
            counters: Counters::new(),
        }]);
        let report = CounterComparisonFixture::report(&before, &after, &[]);
        assert!(report.starts_with(
            "The check fails:\n\n\
             - the candidate has no `allocator.allocated_bytes` for `warehouse`, so its growth \
             cannot be checked\n\
             - the candidate has no `allocator.allocations` for `warehouse`, so its growth cannot \
             be checked\n"
        ));
        assert!(!report.contains("rose"), "{report}");
    }

    #[test]
    fn a_counter_missing_since_the_accepted_baseline_fails_no_check() {
        let before =
            CounterComparisonFixture::results(&[("warehouse", "allocator.allocations", 4)]);
        let after =
            CounterComparisonFixture::results(&[("warehouse", "emit.emitted_expressions", 20)]);
        let report = CounterComparisonFixture::informational_report(&before, &after);
        assert!(
            report.starts_with(
                "The comparison is incomplete:\n\n- `warehouse` `allocator.allocations`: missing after\n"
            ),
            "{report}"
        );
    }

    #[test]
    fn says_that_an_accepted_baseline_without_counters_is_not_compared() {
        let empty = ResultSet::new(vec![]);
        assert_eq!(
            CounterComparisonFixture::informational_report(&empty, &empty),
            "The accepted baseline has no counters, so no counter is compared with it.\n"
        );
    }
}
