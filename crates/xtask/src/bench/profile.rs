use std::collections::{BTreeMap, BTreeSet};

use super::call_graph::{CallGraph, RecordedCall};
use super::collection_toggles::CollectionToggles;
use super::entry_point_check::EntryPointCheck;
use super::measured_command::MeasuredCommand;
use super::measurement::Measurement;
use crate::failure::TaskFailure;

pub struct ProfileReader<'a> {
    crate_names: &'a BTreeSet<String>,
    entry_point_check: EntryPointCheck,
    command: MeasuredCommand,
}

impl<'a> ProfileReader<'a> {
    const ENTRY_MODULE: &'static str = "cli";

    pub fn new(
        crate_names: &'a BTreeSet<String>,
        entry_point_check: EntryPointCheck,
        command: MeasuredCommand,
    ) -> Self {
        Self {
            crate_names,
            entry_point_check,
            command,
        }
    }

    pub fn read(&self, profile: &str) -> Result<Measurement, TaskFailure> {
        let mut scan = ProfileScan::new(self);
        profile.lines().for_each(|line| scan.consume(line));
        scan.finish()
    }

    fn missing_entry_point(&self, entered: &BTreeSet<&str>) -> Option<Vec<String>> {
        if self.entry_point_check == EntryPointCheck::Skipped {
            return None;
        }
        self.command
            .stage_entry_points()
            .iter()
            .map(|entry_point| self.in_each_crate(entry_point))
            .find(|candidates| {
                !candidates
                    .iter()
                    .any(|candidate| entered.contains(candidate.as_str()))
            })
    }

    fn in_each_crate(&self, path: &str) -> Vec<String> {
        self.crate_names
            .iter()
            .map(|crate_name| format!("{crate_name}::{path}"))
            .collect()
    }

    fn costs_of_stages<'text>(&self, calls: &CallGraph<'text>) -> StageCosts<'text> {
        let mut costs = StageCosts::default();
        for call in calls.calls_made_outside(|function| self.is_in_stage(function)) {
            if let Some(stage) = self.stage_of_call(&call) {
                costs.charge(stage, &call);
            }
        }
        costs
    }

    fn is_in_stage(&self, function: &str) -> bool {
        self.module_of(function)
            .is_some_and(|module| module != Self::ENTRY_MODULE)
    }

    fn stage_of_call(&self, call: &RecordedCall) -> Option<String> {
        let callee_module = self.module_of(call.callee)?;
        let enters_stage = match self.module_of(call.caller) {
            Some(caller_module) => {
                caller_module == Self::ENTRY_MODULE && callee_module != Self::ENTRY_MODULE
            }
            None => self.is_stage_entry(call.callee),
        };
        enters_stage.then(|| callee_module.to_string())
    }

    fn is_stage_entry(&self, function: &str) -> bool {
        self.command
            .stage_entry_points()
            .iter()
            .flat_map(|entry_point| self.in_each_crate(entry_point))
            .any(|candidate| candidate == function)
    }

    fn module_of<'name>(&self, function: &'name str) -> Option<&'name str> {
        let item = function.trim_start_matches('<');
        self.crate_names
            .iter()
            .find_map(|crate_name| Self::module_within(item, crate_name))
    }

    fn module_within<'name>(item: &'name str, crate_name: &str) -> Option<&'name str> {
        let path = item.strip_prefix(crate_name)?.strip_prefix("::")?;
        let length =
            path.find(|character: char| !character.is_alphanumeric() && character != '_')?;
        (length > 0).then(|| &path[..length])
    }
}

enum ProfileLine<'a> {
    Events(&'a str),
    Summary(&'a str),
    Caller(&'a str),
    Callee(&'a str),
    Call,
    Other,
}

impl<'a> ProfileLine<'a> {
    fn classify(line: &'a str) -> Self {
        if let Some(header) = line.strip_prefix("events:") {
            Self::Events(header)
        } else if let Some(counts) = line.strip_prefix("summary:") {
            Self::Summary(counts)
        } else if let Some(name) = line.strip_prefix("fn=") {
            Self::Caller(name)
        } else if let Some(name) = line.strip_prefix("cfn=") {
            Self::Callee(name)
        } else if line.starts_with("calls=") {
            Self::Call
        } else {
            Self::Other
        }
    }
}

struct ProfileScan<'reader, 'text> {
    reader: &'reader ProfileReader<'reader>,
    instruction_column: Option<usize>,
    summary: Option<Vec<u64>>,
    caller: &'text str,
    callee: &'text str,
    call_cost_follows: bool,
    calls: CallGraph<'text>,
}

impl<'reader, 'text> ProfileScan<'reader, 'text> {
    const INSTRUCTIONS_EVENT: &'static str = "Ir";

    fn new(reader: &'reader ProfileReader<'reader>) -> Self {
        Self {
            reader,
            instruction_column: None,
            summary: None,
            caller: "",
            callee: "",
            call_cost_follows: false,
            calls: CallGraph::default(),
        }
    }

    fn consume(&mut self, line: &'text str) {
        if self.call_cost_follows {
            self.call_cost_follows = false;
            self.record_call(line);
            return;
        }
        match ProfileLine::classify(line) {
            ProfileLine::Events(header) => self.instruction_column = Self::column_of(header),
            ProfileLine::Summary(counts) => self.summary = Some(Self::counts(counts)),
            ProfileLine::Caller(name) => self.caller = name,
            ProfileLine::Callee(name) => self.callee = name,
            ProfileLine::Call => self.call_cost_follows = true,
            ProfileLine::Other => {}
        }
    }

    fn record_call(&mut self, cost_line: &str) {
        let Some(column) = self.instruction_column else {
            return;
        };
        let counts = Self::counts(cost_line.split_once(' ').map_or("", |(_, counts)| counts));
        let cost = Self::count_at(&counts, column);
        self.calls.record(RecordedCall {
            caller: self.caller,
            callee: self.callee,
            cost,
        });
    }

    fn finish(self) -> Result<Measurement, TaskFailure> {
        let column = self
            .instruction_column
            .ok_or(TaskFailure::malformed_profile("events"))?;
        let summary = self
            .summary
            .ok_or(TaskFailure::malformed_profile("summary"))?;
        if self.calls.cost_into(CollectionToggles::THREAD_ENTRY) == 0 {
            return Err(CollectionToggles::nothing_collected());
        }
        let costs = self.reader.costs_of_stages(&self.calls);
        if let Some(candidates) = self.reader.missing_entry_point(&costs.entered) {
            return Err(TaskFailure::stage_entry_missing(&candidates));
        }
        Measurement::new(costs.stages, Self::count_at(&summary, column))
            .map_err(|excess| TaskFailure::new(excess.to_string()))
    }

    fn column_of(header: &str) -> Option<usize> {
        header
            .split_whitespace()
            .position(|event| event == Self::INSTRUCTIONS_EVENT)
    }

    fn count_at(counts: &[u64], column: usize) -> u64 {
        counts.get(column).copied().unwrap_or(0)
    }

    fn counts(fields: &str) -> Vec<u64> {
        fields
            .split_whitespace()
            .map(|field| field.parse().unwrap_or(0))
            .collect()
    }
}

#[derive(Default)]
struct StageCosts<'text> {
    stages: BTreeMap<String, u64>,
    entered: BTreeSet<&'text str>,
}

impl<'text> StageCosts<'text> {
    fn charge(&mut self, stage: String, call: &RecordedCall<'text>) {
        *self.stages.entry(stage).or_default() += call.cost;
        self.entered.insert(call.callee);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ReaderFixture<'a> {
        command: MeasuredCommand,
        crate_names: &'a [&'a str],
        entry_point_check: EntryPointCheck,
    }

    impl ReaderFixture<'_> {
        fn read(&self, profile: &str) -> Result<Measurement, TaskFailure> {
            let crate_names = self.crate_names.iter().map(ToString::to_string).collect();
            ProfileReader::new(&crate_names, self.entry_point_check, self.command).read(profile)
        }
    }

    struct ProfileFixture;

    impl ProfileFixture {
        const ONE_CRATE: &'static str = include_str!("../../fixtures/bench/callgrind.out");
        const THREAD_ENTRY_COST: u64 = 1000;
        const NOTHING_COLLECTED: &'static str = "callgrind collected nothing under \
             `--toggle-collect=std::sys::backtrace::__rust_begin_short_backtrace`";
        const EMIT_ENTERED_UNDER_BUILD: &'static str = "\n\
             fn=compiler::build::formatting::EmittedFormatting::apply\n\
             cfn=compiler::emit::rust_emitter::RustEmitter::emit\n\
             calls=1 0\n\
             0 7\n";
        const LINT_CALLS_OF_AN_ITERATOR: &'static str = "\n\
             fn=<core::iter::adapters::GenericShunt<I,R> as core::iter::traits::iterator::Iterator>::next\n\
             cfn=compiler::lint::linter::Linter::lint\n\
             calls=1 0\n\
             0 70\n\
             cfn=compiler::lint::core_forms::CoreForms::expr\n\
             calls=1 0\n\
             0 9\n";
        const TRIAL_UNDER_LINT: &'static str = "\n\
             fn=compiler::lint::linter::Linter::lint\n\
             cfn=compiler::cli::trial_stages::TrialStages::check\n\
             calls=1 0\n\
             0 40\n\
             cfn=compiler::cli::trial_stages::TrialStages::emit\n\
             calls=1 0\n\
             0 25\n";
        const TRIAL_OUTSIDE_LINT: &'static str = "\n\
             fn=compiler::cli::Terminal::emit\n\
             cfn=compiler::cli::trial_stages::TrialStages::check\n\
             calls=1 0\n\
             0 40\n\
             cfn=compiler::cli::trial_stages::TrialStages::emit\n\
             calls=1 0\n\
             0 25\n";
        const TRIAL_STAGES: &'static str = "\n\
             fn=compiler::cli::trial_stages::TrialStages::check\n\
             cfn=compiler::check::ProgramChecker::check\n\
             calls=1 0\n\
             0 38\n\
             \n\
             fn=compiler::cli::trial_stages::TrialStages::emit\n\
             cfn=compiler::emit::rust_emitter::RustEmitter::emit\n\
             calls=1 0\n\
             0 20\n";
        const RENAMED_THREAD_ENTRY: &'static str = "events: Ir\n\
             summary: 900\n\
             fn=compiler::cli::Terminal::emit\n\
             cfn=compiler::expand::Expander::expand\n\
             calls=1 0\n\
             0 300\n\
             cfn=compiler::check::ProgramChecker::check\n\
             calls=1 0\n\
             0 200\n\
             cfn=compiler::emit::rust_emitter::RustEmitter::emit\n\
             calls=1 0\n\
             0 100\n\
             cfn=compiler::build::formatting::EmittedFormatting::apply\n\
             calls=1 0\n\
             0 100\n\
             \n\
             fn=compiler::expand::Expander::expand\n\
             cfn=__rustc::__rust_alloc\n\
             calls=3 0\n\
             0 300\n";
        const TWO_CRATES: &'static str =
            include_str!("../../fixtures/bench/callgrind-two-crates.out");
        const COMPILER: [&'static str; 1] = ["compiler"];
        const COMPILER_AND_FRONT_END: [&'static str; 2] = ["compiler", "compiler_front"];
        const STAGE_ROWS: [(&'static str, u64); 6] = [
            ("build", 20),
            ("check", 300),
            ("emit", 50),
            ("expand", 500),
            ("other", 130),
            ("total", 1000),
        ];
        const BUILD_CALLS: &'static str = "\nfn=compiler::build::formatting::EmittedFormatting::apply\n\
             0 4\n\
             cfn=__rustc::__rust_alloc_zeroed\n\
             calls=1 0\n\
             0 5\n\
             cfn=alloc::raw_vec::RawVecInner<A>::reserve::do_reserve_and_handle\n\
             calls=1 0\n\
             0 3\n\
             cfn=compiler::build::token_alignment::RustTokens::scan\n\
             calls=1 0\n\
             0 8\n\
             \n\
             fn=compiler::build::token_alignment::RustTokens::scan\n\
             0 3\n\
             cfn=compiler::build::token_alignment::RustTokens::push\n\
             calls=1 0\n\
             0 5\n\
             \n\
             fn=compiler::build::token_alignment::RustTokens::push\n\
             0 3\n\
             cfn=__rustc::__rust_alloc\n\
             calls=1 0\n\
             0 2\n";

        fn read_with_thread_entry(
            profile: &str,
            crate_names: &[&str],
            entry_point_check: EntryPointCheck,
        ) -> Result<Measurement, TaskFailure> {
            Self::read(
                &Self::with_thread_entry(profile),
                crate_names,
                entry_point_check,
            )
        }

        fn read(
            profile: &str,
            crate_names: &[&str],
            entry_point_check: EntryPointCheck,
        ) -> Result<Measurement, TaskFailure> {
            ReaderFixture {
                command: MeasuredCommand::Emit,
                crate_names,
                entry_point_check,
            }
            .read(profile)
        }

        fn read_lint_run(profile: &str) -> Result<Measurement, TaskFailure> {
            ReaderFixture {
                command: MeasuredCommand::Lint,
                crate_names: &Self::COMPILER,
                entry_point_check: EntryPointCheck::Enforced,
            }
            .read(&Self::with_thread_entry(profile))
        }

        fn lint_run_rows(trial: &str) -> Vec<(String, u64)> {
            let profile = format!(
                "{}{}{trial}{}",
                Self::ONE_CRATE,
                Self::LINT_CALLS_OF_AN_ITERATOR,
                Self::TRIAL_STAGES
            );
            Self::rows(&Self::read_lint_run(&profile).unwrap())
        }

        fn with_thread_entry(profile: &str) -> String {
            format!(
                "{profile}{}",
                Self::thread_entry_call(Self::THREAD_ENTRY_COST)
            )
        }

        fn thread_entry_failure(profile: &str, entry_point_check: EntryPointCheck) -> String {
            Self::failure_text(Self::read(profile, &Self::COMPILER, entry_point_check))
        }

        fn failure_text(result: Result<Measurement, TaskFailure>) -> String {
            result.map_or_else(
                |failure| failure.to_string(),
                |measurement| format!("measured {:?}", Self::rows(&measurement)),
            )
        }

        fn thread_entry_call(cost: u64) -> String {
            format!(
                "\nfn=std::rt::lang_start::{{{{closure}}}}\n\
                 cfn=std::sys::backtrace::__rust_begin_short_backtrace\n\
                 calls=1 0\n\
                 0 {cost}\n"
            )
        }

        fn rows(measurement: &Measurement) -> Vec<(String, u64)> {
            measurement
                .rows()
                .map(|(stage, instructions)| (stage.to_string(), instructions))
                .collect()
        }

        fn stage_rows() -> Vec<(String, u64)> {
            Self::owned_rows(&Self::STAGE_ROWS)
        }

        fn owned_rows(rows: &[(&str, u64)]) -> Vec<(String, u64)> {
            rows.iter()
                .map(|(stage, instructions)| (stage.to_string(), *instructions))
                .collect()
        }

        fn with_calls(calls: &str) -> Measurement {
            let profile = format!("{}{calls}", Self::ONE_CRATE);
            Self::read_with_thread_entry(&profile, &Self::COMPILER, EntryPointCheck::Enforced)
                .unwrap()
        }

        fn without_emit_entry(profile: &str) -> String {
            profile.replace("RustEmitter::emit\n", "RustEmitter::lower\n")
        }
    }

    #[test]
    fn charges_calls_out_of_the_entry_module_to_the_callee_module() {
        let measurement = ProfileFixture::read_with_thread_entry(
            ProfileFixture::ONE_CRATE,
            &ProfileFixture::COMPILER,
            EntryPointCheck::Enforced,
        )
        .unwrap();
        assert_eq!(
            ProfileFixture::rows(&measurement),
            ProfileFixture::stage_rows()
        );
    }

    #[test]
    fn charges_calls_into_another_workspace_crate_to_the_callee_module() {
        let measurement = ProfileFixture::read_with_thread_entry(
            ProfileFixture::TWO_CRATES,
            &ProfileFixture::COMPILER_AND_FRONT_END,
            EntryPointCheck::Enforced,
        )
        .unwrap();
        assert_eq!(
            ProfileFixture::rows(&measurement),
            ProfileFixture::stage_rows()
        );
    }

    #[test]
    fn counts_only_calls_out_of_the_entry_module() {
        let measurement = ProfileFixture::with_calls(ProfileFixture::BUILD_CALLS);
        assert_eq!(
            ProfileFixture::rows(&measurement),
            ProfileFixture::stage_rows()
        );
    }

    #[test]
    fn rejects_a_profile_that_never_enters_a_stage() {
        let failure = ProfileFixture::read_with_thread_entry(
            &ProfileFixture::without_emit_entry(ProfileFixture::ONE_CRATE),
            &ProfileFixture::COMPILER,
            EntryPointCheck::Enforced,
        )
        .unwrap_err();
        assert!(
            failure
                .to_string()
                .contains("into `compiler::emit::rust_emitter::RustEmitter::emit`,")
        );
    }

    #[test]
    fn names_the_missing_entry_point_in_each_workspace_crate() {
        let failure = ProfileFixture::read_with_thread_entry(
            &ProfileFixture::without_emit_entry(ProfileFixture::TWO_CRATES),
            &ProfileFixture::COMPILER_AND_FRONT_END,
            EntryPointCheck::Enforced,
        )
        .unwrap_err();
        assert!(failure.to_string().contains(
            "into `compiler::emit::rust_emitter::RustEmitter::emit` or `compiler_front::emit::rust_emitter::RustEmitter::emit`,"
        ));
    }

    #[test]
    fn requires_the_lint_entry_point_of_a_lint_run() {
        let read = ProfileFixture::read_lint_run(ProfileFixture::ONE_CRATE);
        let failure = ProfileFixture::failure_text(read);
        assert!(
            failure.contains("into `compiler::lint::linter::Linter::lint`,"),
            "{failure}"
        );
    }

    #[test]
    fn charges_an_entry_point_that_an_iterator_of_the_standard_library_calls() {
        let profile = format!(
            "{}{}",
            ProfileFixture::ONE_CRATE,
            ProfileFixture::LINT_CALLS_OF_AN_ITERATOR
        );
        let measurement = ProfileFixture::read_lint_run(&profile).unwrap();
        assert_eq!(measurement.instructions_of("lint"), Some(70));
    }

    #[test]
    fn charges_a_stage_that_runs_inside_lint_to_lint_alone() {
        assert_eq!(
            ProfileFixture::lint_run_rows(ProfileFixture::TRIAL_UNDER_LINT),
            ProfileFixture::owned_rows(&[
                ("build", 20),
                ("check", 300),
                ("emit", 50),
                ("expand", 500),
                ("lint", 70),
                ("other", 60),
                ("total", 1000),
            ])
        );
    }

    #[test]
    fn charges_the_same_calls_outside_lint_to_their_own_stages() {
        assert_eq!(
            ProfileFixture::lint_run_rows(ProfileFixture::TRIAL_OUTSIDE_LINT),
            ProfileFixture::owned_rows(&[
                ("build", 20),
                ("check", 338),
                ("emit", 70),
                ("expand", 500),
                ("lint", 70),
                ("other", 2),
                ("total", 1000),
            ])
        );
    }

    #[test]
    fn follows_the_calls_of_a_program_whose_main_is_at_the_root_of_the_crate() {
        let calls = "\nfn=compiler::main\n\
             cfn=compiler::cli::Terminal::emit\n\
             calls=1 0\n\
             0 1000\n";
        let measurement = ProfileFixture::with_calls(calls);
        assert_eq!(
            ProfileFixture::rows(&measurement),
            ProfileFixture::stage_rows()
        );
    }

    #[test]
    fn rejects_a_profile_whose_stage_rows_exceed_the_whole_run() {
        let profile = ProfileFixture::ONE_CRATE.replace("summary: 1000", "summary: 800");
        let failure = ProfileFixture::failure_text(ProfileFixture::read_with_thread_entry(
            &profile,
            &ProfileFixture::COMPILER,
            EntryPointCheck::Skipped,
        ));
        assert_eq!(
            failure,
            "the stage rows add up to 870 instructions, more than the 800 of the whole run, so \
             two rows count the same work: `build` 20, `check` 300, `emit` 50, `expand` 500"
        );
    }

    #[test]
    fn skips_the_entry_points_of_a_baseline() {
        let measurement = ProfileFixture::read_with_thread_entry(
            &ProfileFixture::without_emit_entry(ProfileFixture::ONE_CRATE),
            &ProfileFixture::COMPILER,
            EntryPointCheck::Skipped,
        );
        assert!(measurement.is_ok());
    }

    #[test]
    fn sums_the_cost_of_every_call_into_the_thread_entry() {
        let profile = format!(
            "{}{}{}",
            ProfileFixture::ONE_CRATE,
            ProfileFixture::thread_entry_call(ProfileFixture::THREAD_ENTRY_COST),
            ProfileFixture::thread_entry_call(0)
        );
        let rows = ProfileFixture::read(
            &profile,
            &ProfileFixture::COMPILER,
            EntryPointCheck::Enforced,
        )
        .map(|measurement| ProfileFixture::rows(&measurement))
        .map_err(|failure| failure.to_string());
        assert_eq!(rows, Ok(ProfileFixture::stage_rows()));
    }

    #[test]
    fn names_the_thread_entry_toggle_when_no_call_enters_it() {
        let failure = ProfileFixture::thread_entry_failure(
            ProfileFixture::RENAMED_THREAD_ENTRY,
            EntryPointCheck::Skipped,
        );
        assert!(
            failure.contains(ProfileFixture::NOTHING_COLLECTED),
            "{failure}"
        );
    }

    #[test]
    fn names_the_thread_entry_toggle_when_its_calls_cost_nothing() {
        let profile = format!(
            "{}{}",
            ProfileFixture::RENAMED_THREAD_ENTRY,
            ProfileFixture::thread_entry_call(0)
        );
        let failure = ProfileFixture::thread_entry_failure(&profile, EntryPointCheck::Enforced);
        assert!(
            failure.contains(ProfileFixture::NOTHING_COLLECTED),
            "{failure}"
        );
    }

    #[test]
    fn names_the_thread_entry_toggle_before_a_missing_stage_entry() {
        let profile = ProfileFixture::without_emit_entry(ProfileFixture::RENAMED_THREAD_ENTRY);
        let failure = ProfileFixture::thread_entry_failure(&profile, EntryPointCheck::Enforced);
        assert!(
            failure.contains(ProfileFixture::NOTHING_COLLECTED),
            "{failure}"
        );
    }

    #[test]
    fn rejects_a_stage_entered_only_from_outside_the_command_line_module() {
        let profile = format!(
            "{}{}",
            ProfileFixture::without_emit_entry(ProfileFixture::ONE_CRATE),
            ProfileFixture::EMIT_ENTERED_UNDER_BUILD
        );
        let failure = ProfileFixture::failure_text(ProfileFixture::read_with_thread_entry(
            &profile,
            &ProfileFixture::COMPILER,
            EntryPointCheck::Enforced,
        ));
        assert!(
            failure.contains("into `compiler::emit::rust_emitter::RustEmitter::emit`,"),
            "{failure}"
        );
    }

    #[test]
    fn rejects_a_profile_without_a_summary() {
        let failure = ProfileFixture::read_with_thread_entry(
            "events: Ir\n",
            &ProfileFixture::COMPILER,
            EntryPointCheck::Enforced,
        );
        assert!(failure.unwrap_err().to_string().contains("summary"));
    }
}
