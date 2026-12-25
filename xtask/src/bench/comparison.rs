use std::collections::BTreeSet;

use super::change::Change;
use super::counter_comparison::CounterComparison;
use super::growth_change::GrowthChange;
use super::growth_policy::GrowthPolicy;
use super::growth_policy::instruction_gate::InstructionGate;
use super::measurement::Measurement;
use super::reference::Reference;
use super::results::{ProgramResult, ResultSet};
use super::table::MarkdownTable;

pub struct Comparison<'a> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
    reference: Reference,
    instructions: InstructionGate<'a>,
    counters: CounterComparison<'a>,
}

type RisenStages<'a> = BTreeSet<(&'a str, &'a str)>;

impl<'a> Comparison<'a> {
    const HEADER: [&'static str; 5] = [
        "Program",
        "Stage",
        "Instructions before",
        "Instructions after",
        "Change",
    ];

    const LARGEST_CHANGES: usize = 20;

    pub fn new(
        [baseline, candidate]: [&'a ResultSet; 2],
        counters_accepted: Vec<String>,
        instructions_accepted: Vec<String>,
    ) -> Self {
        Self {
            baseline,
            candidate,
            reference: Reference::Base,
            instructions: InstructionGate::new(baseline, candidate, instructions_accepted),
            counters: CounterComparison::new(baseline, candidate, counters_accepted),
        }
    }

    pub fn against(self, reference: Reference) -> Self {
        Self {
            reference,
            counters: self.counters.against(reference),
            ..self
        }
    }

    pub fn full_report(&self) -> String {
        match self.reference {
            Reference::Base => format!(
                "{}\n{}\n\n{}",
                self.every_change(),
                Self::criterion(),
                Measurement::method()
            ),
            Reference::AcceptedBaseline => self.every_change(),
        }
    }

    fn every_change(&self) -> String {
        let programs = self.programs();
        let risen = self.risen_stages();
        let rows = programs.iter().flat_map(|program| program.rows(&risen));
        format!(
            "{}\n<details><summary>Every stage of every program</summary>\n\n{}\n</details>\n\n{}",
            self.notes(&programs),
            Self::table(rows),
            self.counters.report()
        )
    }

    pub fn brief_report(&self) -> String {
        format!("{}\n{}", self.brief_instructions(), self.counters.report())
    }

    fn brief_instructions(&self) -> String {
        let programs = self.programs();
        let notes = self.note_lines(&programs);
        let changed = Self::changed_stages(&programs);
        if changed.is_empty() && notes.is_empty() {
            return "No instruction count changed.\n".to_string();
        }
        format!(
            "{}{}",
            self.list(notes),
            Self::largest_changes(changed, &self.risen_stages())
        )
    }

    fn programs(&self) -> Vec<ProgramComparison<'a>> {
        self.program_names()
            .into_iter()
            .map(|program| self.compare_program(program))
            .collect()
    }

    fn program_names(&self) -> BTreeSet<&'a str> {
        [self.baseline, self.candidate]
            .into_iter()
            .flat_map(ResultSet::programs)
            .map(|result| result.program.as_str())
            .collect()
    }

    fn compare_program(&self, program: &'a str) -> ProgramComparison<'a> {
        let measured = |results: &'a ResultSet| {
            results
                .find(program)
                .and_then(|result: &'a ProgramResult| result.measurement.as_ref())
        };
        match (measured(self.baseline), measured(self.candidate)) {
            (Some(before), Some(after)) => {
                ProgramComparison::Measured(StageChange::all(program, before, after))
            }
            (None, _) => ProgramComparison::UnmeasuredBefore(program),
            (_, None) => ProgramComparison::UnmeasuredAfter(program),
        }
    }

    fn risen_stages(&self) -> RisenStages<'a> {
        self.instructions
            .rises()
            .iter()
            .map(GrowthChange::location)
            .collect()
    }

    fn notes(&self, programs: &[ProgramComparison]) -> String {
        self.list(self.note_lines(programs))
    }

    fn note_lines(&self, programs: &[ProgramComparison]) -> Vec<String> {
        let unmeasured_before = programs
            .iter()
            .filter_map(ProgramComparison::unmeasured_before_note);
        self.instructions
            .notes(self.reference)
            .into_iter()
            .chain(unmeasured_before)
            .collect()
    }

    fn list(&self, notes: Vec<String>) -> String {
        if notes.is_empty() {
            return format!(
                "No stage of any program rose more than {}.\n",
                GrowthPolicy::INSTRUCTIONS.tolerance()
            );
        }
        let list: String = notes.iter().map(|note| format!("- {note}\n")).collect();
        let heading = self.reference.introduce(&format!(
            "These stages rose more than {}, are missing, or could not be compared",
            GrowthPolicy::INSTRUCTIONS.tolerance()
        ));
        format!("{heading}\n\n{list}")
    }

    fn criterion() -> String {
        format!(
            "A stage rises when its instruction count grows by more than {}. The check \
             compares each stage with the base branch's counts, not with the accepted \
             baseline, and fails on a rise unless an `{}` trailer names its program.",
            GrowthPolicy::INSTRUCTIONS.tolerance(),
            GrowthPolicy::INSTRUCTIONS.trailer()
        )
    }

    fn changed_stages<'report>(
        programs: &'report [ProgramComparison<'report>],
    ) -> Vec<&'report StageChange<'report>> {
        let mut changed: Vec<&StageChange> = programs
            .iter()
            .flat_map(ProgramComparison::stages)
            .filter(|stage| stage.instructions.differs())
            .collect();
        changed.sort_by(|left, right| right.share().total_cmp(&left.share()));
        changed
    }

    fn largest_changes(changed: Vec<&StageChange>, risen: &RisenStages) -> String {
        if changed.is_empty() {
            return String::new();
        }
        let shown = changed.len().min(Self::LARGEST_CHANGES);
        let rows = changed.iter().take(shown).map(|stage| stage.row(risen));
        format!(
            "\nThe {shown} largest of {} changes:\n\n{}",
            changed.len(),
            Self::table(rows)
        )
    }

    fn table(rows: impl Iterator<Item = Vec<String>>) -> MarkdownTable {
        let mut table = MarkdownTable::new(&Self::HEADER);
        rows.for_each(|row| table.push(row));
        table
    }
}

enum ProgramComparison<'a> {
    Measured(Vec<StageChange<'a>>),
    UnmeasuredBefore(&'a str),
    UnmeasuredAfter(&'a str),
}

impl ProgramComparison<'_> {
    const UNMEASURED_BEFORE: &'static str = "not measured before";
    const UNMEASURED_AFTER: &'static str = "not measured after";

    fn unmeasured_before_note(&self) -> Option<String> {
        match self {
            Self::UnmeasuredBefore(program) => {
                Some(format!("`{program}` was {}", Self::UNMEASURED_BEFORE))
            }
            Self::Measured(_) | Self::UnmeasuredAfter(_) => None,
        }
    }

    fn stages(&self) -> &[StageChange<'_>] {
        match self {
            Self::Measured(stages) => stages,
            Self::UnmeasuredBefore(_) | Self::UnmeasuredAfter(_) => &[],
        }
    }

    fn rows(&self, risen: &RisenStages) -> Vec<Vec<String>> {
        match self {
            Self::Measured(stages) => stages.iter().map(|stage| stage.row(risen)).collect(),
            Self::UnmeasuredBefore(program) => {
                vec![Self::unmeasured_row(program, Self::UNMEASURED_BEFORE)]
            }
            Self::UnmeasuredAfter(program) => {
                vec![Self::unmeasured_row(program, Self::UNMEASURED_AFTER)]
            }
        }
    }

    fn unmeasured_row(program: &str, reason: &str) -> Vec<String> {
        let mut row = vec![program.to_string(), reason.to_string()];
        row.resize(Comparison::HEADER.len(), String::new());
        row
    }
}

struct StageChange<'a> {
    program: &'a str,
    stage: &'a str,
    program_instructions: u64,
    instructions: Change,
}

impl<'a> StageChange<'a> {
    fn all(program: &'a str, before: &'a Measurement, after: &'a Measurement) -> Vec<Self> {
        let modules: BTreeSet<&str> = before.modules().chain(after.modules()).collect();
        let program_instructions = before.total();
        modules
            .into_iter()
            .chain([Measurement::OTHER, Measurement::TOTAL])
            .map(|stage| Self {
                program,
                stage,
                program_instructions,
                instructions: before.change_of(stage, after),
            })
            .collect()
    }

    fn share(&self) -> f64 {
        self.instructions.difference().abs() / self.program_instructions.max(1) as f64
    }

    fn row(&self, risen: &RisenStages) -> Vec<String> {
        let instruction_change = match risen.contains(&(self.program, self.stage)) {
            true => format!("**{}**", self.instructions.percent()),
            false => self.instructions.percent(),
        };
        let mut row = vec![self.program.to_string(), self.stage.to_string()];
        row.extend(self.instructions.counts());
        row.push(instruction_change);
        row
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::bench::results::Counters;

    struct ComparisonFixture;

    impl ComparisonFixture {
        const PROGRAM_INSTRUCTIONS: u64 = 1_000_000;
        const NO_RISE: &'static str = "No stage of any program rose more than 1% and by more \
            than 0.01% of the program's instructions.\n";

        fn with_unmeasured(stages: &[(&str, u64)]) -> ResultSet {
            let orders = ProgramResult {
                program: "orders".to_string(),
                measurement: None,
                counters: Counters::new(),
            };
            ResultSet::new(vec![Self::inventory(stages), orders])
        }

        fn measured_only(stages: &[(&str, u64)]) -> ResultSet {
            ResultSet::new(vec![Self::inventory(stages)])
        }

        fn inventory(stages: &[(&str, u64)]) -> ProgramResult {
            let stages: BTreeMap<String, u64> = stages
                .iter()
                .map(|(stage, instructions)| (stage.to_string(), *instructions))
                .collect();
            ProgramResult {
                program: "inventory".to_string(),
                measurement: Some(Measurement::new(stages, Self::PROGRAM_INSTRUCTIONS).unwrap()),
                counters: Counters::new(),
            }
        }

        fn expand(instructions: u64) -> (&'static str, u64) {
            ("expand", instructions)
        }

        fn source(instructions: u64) -> (&'static str, u64) {
            ("source", instructions)
        }

        fn report(before: &ResultSet, after: &ResultSet) -> String {
            Comparison::new([before, after], Vec::new(), Vec::new()).full_report()
        }

        fn brief(before: &ResultSet, after: &ResultSet) -> String {
            Comparison::new([before, after], Vec::new(), Vec::new()).brief_report()
        }

        fn names(programs: &[&str]) -> Vec<String> {
            programs.iter().map(|program| program.to_string()).collect()
        }

        fn risen_in_both(count: u64) -> ResultSet {
            let mut inventory = Self::inventory(&[Self::expand(count)]);
            inventory.counters = Counters::from([("allocator.allocations".to_string(), count)]);
            ResultSet::new(vec![inventory])
        }

        fn brief_accepting(counters: &[&str], instructions: &[&str]) -> String {
            let before = Self::risen_in_both(500_000);
            let after = Self::risen_in_both(510_000);
            Comparison::new(
                [&before, &after],
                Self::names(counters),
                Self::names(instructions),
            )
            .brief_report()
        }
    }

    #[test]
    fn lists_each_rise_the_gate_fails_on() {
        let before = ComparisonFixture::with_unmeasured(&[ComparisonFixture::expand(500_000)]);
        let after = ComparisonFixture::with_unmeasured(&[ComparisonFixture::expand(510_000)]);
        let report = ComparisonFixture::report(&before, &after);
        assert!(report.starts_with(
            "These stages rose more than 1% and by more than 0.01% of the program's \
             instructions, are missing, or could not be compared:\n\n\
             - `inventory` `expand`: 500,000 to 510,000 (+2.00%), and no \
             `Instructions-Accepted:` trailer names the program\n\
             - `orders` was not measured before\n"
        ));
    }

    #[test]
    fn bolds_a_rise_the_gate_fails_on() {
        let before = ComparisonFixture::with_unmeasured(&[ComparisonFixture::expand(500_000)]);
        let after = ComparisonFixture::with_unmeasured(&[ComparisonFixture::expand(510_000)]);
        let report = ComparisonFixture::report(&before, &after);
        assert!(report.contains("| inventory | expand | 500,000 | 510,000 | **+2.00%** |"));
        assert!(report.contains("| orders | not measured before |  |  |  |"));
    }

    #[test]
    fn reports_no_change_when_every_count_held() {
        let before = ComparisonFixture::measured_only(&[ComparisonFixture::expand(500_000)]);
        let after = ComparisonFixture::measured_only(&[ComparisonFixture::expand(500_000)]);
        assert_eq!(
            ComparisonFixture::brief(&before, &after),
            "No instruction count changed.\n\n\
             The base has no counters, so no counter is checked for growth.\n"
        );
        assert!(ComparisonFixture::report(&before, &after).starts_with(ComparisonFixture::NO_RISE));
    }

    #[test]
    fn names_every_rise_then_ranks_changes_by_their_share_of_the_program() {
        let before = ComparisonFixture::measured_only(&[
            ComparisonFixture::expand(500_000),
            ComparisonFixture::source(100),
        ]);
        let after = ComparisonFixture::measured_only(&[
            ComparisonFixture::expand(510_000),
            ComparisonFixture::source(250),
        ]);
        let report = ComparisonFixture::brief(&before, &after);
        assert!(report.starts_with(
            "These stages rose more than 1% and by more than 0.01% of the program's \
             instructions, are missing, or could not be compared:\n\n\
             - `inventory` `expand`: 500,000 to 510,000 (+2.00%), and no \
             `Instructions-Accepted:` trailer names the program\n\
             - `inventory` `source`: 100 to 250 (+150.00%), and no \
             `Instructions-Accepted:` trailer names the program\n\
             \nThe 3 largest of 3 changes:\n"
        ));
        let expand = report.find("| inventory | expand |").unwrap();
        let source = report.find("| inventory | source |").unwrap();
        assert!(expand < source);
        assert!(report.contains("| inventory | source | 100 | 250 | **+150.00%** |"));
    }

    #[test]
    fn tables_a_tolerated_rise_of_a_tiny_stage_in_both_reports() {
        let before = ComparisonFixture::measured_only(&[ComparisonFixture::source(147)]);
        let after = ComparisonFixture::measured_only(&[ComparisonFixture::source(162)]);
        let row = "| inventory | source | 147 | 162 | +10.20% |";
        for report in [
            ComparisonFixture::report(&before, &after),
            ComparisonFixture::brief(&before, &after),
        ] {
            assert!(report.starts_with(ComparisonFixture::NO_RISE), "{report}");
            assert!(report.contains(row), "{report}");
        }
    }

    #[test]
    fn names_a_missing_stage_and_the_trailer_that_accepts_it() {
        let before = ComparisonFixture::measured_only(&[
            ComparisonFixture::expand(500_000),
            ComparisonFixture::source(100),
        ]);
        let after = ComparisonFixture::measured_only(&[ComparisonFixture::expand(500_000)]);
        let instructions = ComparisonFixture::names(&["inventory"]);
        let report = Comparison::new([&before, &after], Vec::new(), instructions).brief_report();
        assert!(
            report.contains(
                "- `inventory` `source`: missing after, and `Instructions-Accepted:` names the \
                 program\n"
            ),
            "{report}"
        );
    }

    #[test]
    fn notes_a_program_the_candidate_did_not_measure_once() {
        let before = ComparisonFixture::measured_only(&[ComparisonFixture::expand(500_000)]);
        let after = ResultSet::new(vec![]);
        let report = ComparisonFixture::report(&before, &after);
        assert!(
            report.contains(
                ":\n\n- `inventory` was not measured after, and no `Instructions-Accepted:` \
                 trailer names the program\n\n"
            ),
            "{report}"
        );
        assert!(
            report.contains("| inventory | not measured after |  |  |  |"),
            "{report}"
        );
    }

    #[test]
    fn a_report_against_the_accepted_baseline_words_no_rise_as_a_failure() {
        let before = ComparisonFixture::risen_in_both(500_000);
        let after = ComparisonFixture::risen_in_both(510_000);
        let comparison = Comparison::new([&before, &after], Vec::new(), Vec::new())
            .against(Reference::AcceptedBaseline);
        let brief = comparison.brief_report();
        assert!(
            brief.starts_with(
                "These stages rose more than 1% and by more than 0.01% of the program's \
                 instructions, are missing, or could not be compared. The check does not compare \
                 counts with the accepted baseline, so this list does not fail it:\n\n\
                 - `inventory` `expand`: 500,000 to 510,000 (+2.00%)\n\nThe "
            ),
            "{brief}"
        );
        assert!(
            brief.contains(
                "These counters rose more than 1%, or are missing. The check does not compare \
                 counts with the accepted baseline, so this list does not fail it:\n\n\
                 - `inventory` `allocator.allocations`: 500,000 to 510,000 (+2.00%)\n"
            ),
            "{brief}"
        );
        for report in [brief, comparison.full_report()] {
            assert!(report.contains("| inventory | expand |"), "{report}");
            assert!(!report.contains("trailer"), "{report}");
        }
    }

    #[test]
    fn a_counters_trailer_does_not_accept_an_instruction_rise() {
        let report = ComparisonFixture::brief_accepting(&["inventory"], &[]);
        assert!(
            report.contains(
                "- `inventory` `expand`: 500,000 to 510,000 (+2.00%), and no \
                 `Instructions-Accepted:` trailer names the program\n"
            ),
            "{report}"
        );
        assert!(
            report.contains(
                "- `inventory` `allocator.allocations`: 500,000 to 510,000 (+2.00%), and \
                 `Counters-Accepted:` names the program\n"
            ),
            "{report}"
        );
    }

    #[test]
    fn an_instructions_trailer_does_not_accept_a_counter_rise() {
        let report = ComparisonFixture::brief_accepting(&[], &["inventory"]);
        assert!(
            report.contains(
                "- `inventory` `expand`: 500,000 to 510,000 (+2.00%), and \
                 `Instructions-Accepted:` names the program\n"
            ),
            "{report}"
        );
        assert!(
            report.contains(
                "- `inventory` `allocator.allocations`: 500,000 to 510,000 (+2.00%), and no \
                 `Counters-Accepted:` trailer names the program\n"
            ),
            "{report}"
        );
    }

    #[test]
    fn does_not_call_a_stage_new_in_the_candidate_a_rise() {
        let before = ComparisonFixture::measured_only(&[ComparisonFixture::expand(500_000)]);
        let after = ComparisonFixture::measured_only(&[
            ComparisonFixture::expand(500_000),
            ComparisonFixture::source(100),
        ]);
        let report = ComparisonFixture::report(&before, &after);
        assert!(report.starts_with(ComparisonFixture::NO_RISE));
        assert!(
            report.contains("| inventory | source | 0 | 100 | new |"),
            "{report}"
        );
    }

    #[test]
    fn lists_an_unmeasured_program_in_the_brief_report() {
        let results = ComparisonFixture::with_unmeasured(&[ComparisonFixture::expand(500_000)]);
        assert_eq!(
            ComparisonFixture::brief(&results, &results),
            "These stages rose more than 1% and by more than 0.01% of the program's \
             instructions, are missing, or could not be compared:\n\n\
             - `orders` was not measured before\n\n\
             The base has no counters, so no counter is checked for growth.\n"
        );
    }

    #[test]
    fn defines_a_rise_in_the_full_report() {
        let results = ResultSet::new(vec![]);
        let report = ComparisonFixture::report(&results, &results);
        assert!(report.contains(
            "The check compares each stage with the base branch's counts, not with the \
             accepted baseline, and fails on a rise unless an `Instructions-Accepted:` trailer \
             names its program."
        ));
    }

    #[test]
    fn tables_the_counters_in_both_reports() {
        let mut inventory = ComparisonFixture::inventory(&[ComparisonFixture::expand(500_000)]);
        inventory.counters = Counters::from([("allocator.allocated_bytes".to_string(), 4096)]);
        let results = ResultSet::new(vec![inventory]);
        let row = "| inventory | allocator.allocated_bytes | 4,096 | 4,096 | +0.00% |";
        assert!(ComparisonFixture::report(&results, &results).contains(row));
        assert!(ComparisonFixture::brief(&results, &results).contains(row));
    }
}
