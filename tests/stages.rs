mod heavy_run;
mod support;

use std::collections::BTreeSet;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use knave::cli::{FrontEndStack, ReferencePages};
use knave::core::KernelForm;
use knave::language::Language;
use knave::reader::Form;
use knave_agree::LeftOutFixtures;

use heavy_run::admission::Admission;
use heavy_run::{HeavyTestRun, Narrowing, RunEnvironment, TestArguments};
use support::{
    AgreementReport, ExplanationExamples, Fixture, FixtureGlob, FixtureQueue, FixtureReports,
    FormatFailures, GuideLinks, HeaderAgreement, LintFixture, NotingProgram, PreludePages,
    ReadBackAgreement, RebuiltFolder, ReferenceIndex, ReferencePage, RunFolder,
    SavedPreludeAgreement, ScratchFolder, SharedOutcomes, SkillPage, StageOutcome, StageRun,
    StageTestSource, TestBinaryProbe,
};

const REFERENCE_INDEX_OF_ONE_PAGE: &str = "# Language reference\n\n- [Bindings](reference/bindings.md): names.\n- [Types](reference/types.md): types.\n";
const REFERENCE_PAGE_OF_UNCLOSED_EXAMPLE: &str =
    "# Sample\n\n```knave\n(defn main () (println 1))\n\n```text\n1\n```\n";
const REFERENCE_PAGE_OF_TWO_HEADINGS: &str =
    "# Sample\n\n## Change a binding with `set!`\n\n### What may sit below its use\n";
const GUIDE_LINKING_TWO_HEADINGS: &str = "See [set!](reference/sample.md#change-a-binding-with-set), [order](reference/sample.md#what-may-sit-below-its-use) and [the page](reference/sample.md).\n";
const GUIDE_LINKING_RENAMED_HEADING: &str =
    "See [set!](reference/sample.md#change-a-name-with-set) and [x](reference/missing.md).\n";
const REFERENCE_PAGE_OF_OTHER_OUTPUT: &str =
    "# Sample\n\n```knave\n(defn main () (println 1))\n```\n\n```text\n2\n```\n";
const REFERENCE_PAGE_WITHOUT_OUTPUT: &str =
    "# Sample\n\n```knave\n(defn main () (println 1))\n```\n";
const REFERENCE_PAGE_OF_MISLAID_EXAMPLE: &str =
    "# Sample\n\n```knave\n(defn main ()  (println 1))\n```\n\n```text\n1\n```\n";
const REFERENCE_PAGE_OF_UNREADABLE_EXAMPLE: &str =
    "# Sample\n\n```knave\n(defn main ()\n```\n\n```text\n1\n```\n";
const REFERENCE_PAGE_NAMING_LOCAL: &str = "# Sample\n\nNever write `local`.\n";
const REFERENCE_PAGE_NAMING_A_LONGER_WORD: &str =
    "# Sample\n\nA locality or a `local_note` is not a binding.\n";
const REFERENCE_PAGE_OF_UNDEFINED_TERM: &str =
    "# Sample\n\nSee [let](/docs/prelude/syntax/#let) and [lett](/docs/prelude/syntax/#lett).\n";
const BORROW_ACROSS_MOVE_FIX: &str = "## Fixes\n\n```knave\n(defn main ()\n  (local grid (vec 1 2))\n  (local first (at grid 0))\n  (local next (assoc grid 0 3))\n  (println (at next 0) \" \" first))\n```\n";
const SECOND_TRAIT_PATH_EXAMPLE: &str = "## Erroneous example\n\n```knave\n(deftrait printable (rust \"std::fmt::Display\") i64)\n\n(defn main ()\n  (println 1))\n```\n";
const TITLE_QUOTING_EXPLANATION: &str = "The compiler says cannot find `distnce` in this scope.\n\n## Erroneous example\n\n```knave\n(defn main ()\n  (println distnce))\n```\n";
const WARNING_TITLE_QUOTING_EXPLANATION: &str = "The compiler says `printable` binds the Rust trait that `display` already binds.\n\n## Erroneous example\n\n```knave\n(deftrait printable (rust \"std::fmt::Display\") i64)\n\n(defn main ()\n  (println 1))\n```\n";
const MISSING_MAIN_EXAMPLE: &str = "## Erroneous example\n\n```knave\n(defn helper () 1)\n```\n";
const PROJECT_EXAMPLE: &str = "## Erroneous example\n\n```knave\n;; project.knv\n(libraries)\n;; src/main.knv\n(defn main () (println 1))\n```\n";
const REPL_EXAMPLE: &str = "## Erroneous example\n\n```knave\n;; knave repl\n(defstruct point :x i64)\n(defn ->point (x) x)\n```\n";
const COMMENTED_EXAMPLE: &str = "## Erroneous example\n\n```knave\n;; knave keeps this note\n;; total.knv holds the sum\n(defn main () (println totl))\n```\n";
const TEXT_ABOVE_FILES_EXAMPLE: &str =
    "## Erroneous example\n\n```knave\n(def stray 1)\n;; project.knv\n(libraries)\n```\n";
const MISLAID_EXAMPLE: &str =
    "## Erroneous example\n\n```knave\n(defn main ()  (println totl))\n```\n";
const MISLAID_PROJECT_EXAMPLE: &str = "## Erroneous example\n\n```knave\n;; knave check\n;; project.knv\n(defproject  greeter)\n;; src/main.knv\n(defn main ()  (println 1))\n```\n";
const MISLAID_REPL_EXAMPLE: &str =
    "## Erroneous example\n\n```knave\n;; knave repl\n(def   total 1)\n(+ total  1)\n```\n";
const DESCRIBED_EXAMPLE: &str =
    "## Described example\n\n```text\n(((( … ))))\n```\n\n```knave\n(def deep (vec))\n```\n";
const UNREADABLE_EXAMPLE: &str = "## Erroneous example\n\n```knave\n(defn main (\n```\n";
const WRONG_SKILL_VALUE: &str = "```knave\n(defn twice (n) (* 2 n))\n\n(twice 2)\n=> 5\n```\n";
const SKILL_VALUE_FROM_ANOTHER_BLOCK: &str =
    "```knave\n(defn twice (n) (* 2 n))\n```\n\n```knave\n(twice 2)\n=> 4\n```\n";
const FAILING_EXIT_FIX: &str = "## Fixes\n\n```knave\n(defn main ()\n  (local empty (the (vec i64) (vec)))\n  (println (at empty 0)))\n```\n";

#[test]
fn reader_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/read/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| Fixture::load(path).read_report());
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn project_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/project/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| Fixture::load(path).project_report());
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn format_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/format/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| Fixture::load(path).format_report());
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn every_repository_source_formats_to_the_same_forms_and_stays_formatted() {
    let failures = FormatFailures::of_repository();
    eprintln!(
        "formatted {} files in {:?}",
        failures.formatted, failures.elapsed
    );
    assert!(
        failures.failed.is_empty(),
        "the formatter fails its checks on:\n{}",
        failures.failed.join("\n")
    );
}

#[test]
fn expand_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/expand/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| {
        SharedOutcomes::of_process().stage_report(path)
    });
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn check_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let glob = FixtureGlob::from_environment();
    let fixtures = "fixtures/check/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    glob.assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| {
        SharedOutcomes::of_process().stage_report(path)
    });
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn loan_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/loans/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| Fixture::load(path).loan_report());
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn text_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/text/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| Fixture::load(path).text_report());
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn emit_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let glob = FixtureGlob::from_environment();
    let fixtures = "fixtures/emit/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    glob.assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| {
        SharedOutcomes::of_process().stage_report(path)
    });
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn run_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let glob = FixtureGlob::from_environment();
    let fixtures = "fixtures/run/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    glob.assert_kept(&paths);
    let reports =
        FixtureReports::compute(paths, |path| SharedOutcomes::of_process().run_report(path));
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn lint_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/lint/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports = FixtureReports::compute(paths, |path| LintFixture::load(path).report());
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn needless_type_lint_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/lint/needless_type/*.knv";
    let project = ProjectLintFixtures::new();
    let reports = project.reports(fixtures);
    insta::glob!(fixtures, |path| {
        if project.is_fixture(path)
            && let Some(report) = reports.report(path)
        {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn needless_derive_lint_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/lint/needless_derive/*.knv";
    let project = ProjectLintFixtures::new();
    let reports = project.reports(fixtures);
    insta::glob!(fixtures, |path| {
        if project.is_fixture(path)
            && let Some(report) = reports.report(path)
        {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn lint_reports_an_unread_binding_in_the_deepest_definition() {
    let body = (0..GeneratedLint::DEEPEST_NESTING)
        .fold(String::from("x"), |inner, _| format!("(if true {inner} 0)"));
    let text = format!(
        "(defn deep (x)\n  (let (unused 1)\n    {body}))\n\n(defn main () (println (deep 1)))\n"
    );
    let report = GeneratedLint::report("deepest_definition.knv", text);
    assert!(
        report.contains("warning[L0801]: `unused` is never read"),
        "{report}"
    );
}

#[test]
fn lint_reports_the_one_unread_parameter_of_a_wide_function() {
    let parameters: Vec<String> = (0..GeneratedLint::WIDEST_PARAMETERS)
        .map(|index| format!("p{index}"))
        .collect();
    let text = format!(
        "(export wide)\n\n(defn wide (unused {})\n  (vec {}))\n\n(defn main ())\n",
        parameters.join(" "),
        parameters.join(" ")
    );
    let report = GeneratedLint::report("wide_function.knv", text);
    assert_eq!(report.matches("warning[").count(), 1, "{report}");
    assert!(
        report.contains("warning[L0806]: parameter `unused` is never read"),
        "{report}"
    );
}

#[test]
fn lint_reaches_a_long_chain_of_private_definitions() {
    let chain: String = (0..GeneratedLint::LONGEST_CHAIN)
        .map(|index| format!("(defn link{index} (n) (link{} n))\n", index + 1))
        .collect();
    let text = format!(
        "{chain}(defn link{} (n) n)\n(defn spare () 1)\n(defn main () (println (link0 1)))\n",
        GeneratedLint::LONGEST_CHAIN
    );
    let report = GeneratedLint::report("long_chain.knv", text);
    assert_eq!(report.matches("warning[").count(), 1, "{report}");
    assert!(
        report.contains("warning[L0807]: `spare` is never used"),
        "{report}"
    );
}

#[test]
fn lint_finds_the_one_unused_name_of_a_wide_use() {
    let names: Vec<String> = (0..GeneratedLint::WIDEST_USE)
        .map(|index| format!("name{index}"))
        .collect();
    let definitions: String = names
        .iter()
        .map(|name| format!("(defn {name} () 1)\n"))
        .collect();
    let module = format!("(export {})\n{definitions}", names.join(" "));
    let reads: String = names[1..].iter().map(|name| format!(" ({name})")).collect();
    let text = format!(
        "(use wide/names {})\n(defn main () (prn (vec{reads})))\n",
        names.join(" ")
    );
    let report = GeneratedLint::report_beside("wide_use.knv", text, ("wide/names.knv", module));
    assert_eq!(report.matches("warning[").count(), 1, "{report}");
    assert!(
        report.contains("warning[L0808]: `name0` is imported but never used"),
        "{report}"
    );
}

#[test]
fn the_lint_read_back_prints_each_definition_as_knave_expand_does() {
    let disagreements = ReadBackAgreement::load().disagreements();
    assert!(
        disagreements.is_empty(),
        "the read-back and the printer differ outside {:?}:\n{}",
        ReadBackAgreement::DELIBERATE_DIFFERENCES,
        disagreements.join("\n")
    );
}

#[test]
fn the_read_back_agreement_holds_every_kernel_form_a_definition_can_hold() {
    let held = ReadBackAgreement::load().kernel_heads();
    let expected: BTreeSet<String> = KernelForm::all()
        .map(|form| form.name().to_string())
        .filter(|name| !ReadBackAgreement::is_never_held(name))
        .collect();
    assert_eq!(
        held,
        expected,
        "forms no read-back holds: {:?}",
        ReadBackAgreement::NEVER_HELD
    );
}

#[test]
fn skill_examples_show_their_values() {
    let failures = SkillPage::written().value_failures();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn skill_example_fails_when_its_value_differs() {
    let skill = SkillPage::new("writing-knave".to_string(), WRONG_SKILL_VALUE.to_string());
    let failures = skill.value_failures();
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("shows `=> 5` but `knave eval` prints:\n4"));
}

#[test]
fn skill_example_sees_no_definition_of_another_block() {
    let skill = SkillPage::new(
        "writing-knave".to_string(),
        SKILL_VALUE_FROM_ANOTHER_BLOCK.to_string(),
    );
    assert_eq!(skill.value_failures().len(), 1);
}

#[test]
fn skill_examples_are_laid_out() {
    let mislaid = SkillPage::written().mislaid_program();
    assert_eq!(mislaid, None);
}

#[test]
fn skill_name_matches_its_folder() {
    let skill = SkillPage::written();
    assert_eq!(skill.declared_name(), Some(skill.folder_name()));
}

#[test]
fn corpus_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/corpus/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let reports =
        FixtureReports::compute(paths, |path| SharedOutcomes::of_process().run_report(path));
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn agree_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let fixtures = "fixtures/agree/*.knv";
    let mut paths = Vec::new();
    insta::glob!(fixtures, |path| paths.push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    let agreement = AgreementReport::new();
    let reports = FixtureReports::compute(paths, move |path| agreement.of(path));
    insta::glob!(fixtures, |path| {
        if let Some(report) = reports.report(path) {
            insta::assert_snapshot!(report);
        }
    });
}

#[test]
fn defn_headers_agree() {
    HeaderAgreement::of("defn").assert_headers_agree();
}

#[test]
fn defmacro_headers_agree() {
    HeaderAgreement::of("defmacro").assert_headers_agree();
}

#[test]
fn defstruct_headers_agree() {
    HeaderAgreement::of("defstruct").assert_headers_agree();
}

#[test]
fn defrule_headers_agree() {
    HeaderAgreement::of("defrule").assert_headers_agree();
}

#[test]
fn saved_prelude_expand_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let mut paths = Vec::new();
    insta::glob!("fixtures/expand/*.knv", |path| paths
        .push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    SavedPreludeAgreement::of(paths, SharedOutcomes::of_process()).assert_loaded_prelude_agrees();
}

#[test]
fn saved_prelude_check_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let glob = FixtureGlob::from_environment();
    let mut paths = Vec::new();
    insta::glob!("fixtures/check/*.knv", |path| paths
        .push(PathBuf::from(path)));
    glob.assert_kept(&paths);
    SavedPreludeAgreement::of(paths, SharedOutcomes::of_process()).assert_loaded_prelude_agrees();
}

#[test]
fn saved_prelude_emit_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let glob = FixtureGlob::from_environment();
    let mut paths = Vec::new();
    insta::glob!("fixtures/emit/*.knv", |path| paths
        .push(PathBuf::from(path)));
    glob.assert_kept(&paths);
    SavedPreludeAgreement::of(paths, SharedOutcomes::of_process()).assert_loaded_prelude_agrees();
}

#[test]
fn saved_prelude_run_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let glob = FixtureGlob::from_environment();
    let mut paths = Vec::new();
    insta::glob!("fixtures/run/*.knv", |path| paths.push(PathBuf::from(path)));
    glob.assert_kept(&paths);
    SavedPreludeAgreement::of(paths, SharedOutcomes::of_process()).assert_loaded_prelude_agrees();
}

#[test]
fn saved_prelude_corpus_fixtures() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let mut paths = Vec::new();
    insta::glob!("fixtures/corpus/*.knv", |path| paths
        .push(PathBuf::from(path)));
    FixtureGlob::from_environment().assert_kept(&paths);
    SavedPreludeAgreement::of(paths, SharedOutcomes::of_process()).assert_loaded_prelude_agrees();
}

#[test]
#[should_panic(expected = "a loaded prelude changes")]
fn a_shared_report_that_differs_from_the_loaded_prelude_fails_the_agreement() {
    static DIFFERING: SharedOutcomes = SharedOutcomes::new();
    let path = Fixture::path_of("check/malformed_enum.knv");
    DIFFERING.get_or_compute(&path, || StageOutcome::Reported("differs".to_string()));
    SavedPreludeAgreement::of(vec![path], &DIFFERING).assert_loaded_prelude_agrees();
}

#[test]
fn tests_that_ask_for_one_outcome_at_once_compute_it_once() {
    let outcomes = SharedOutcomes::new();
    let computed = AtomicUsize::new(0);
    let compute = || {
        computed.fetch_add(1, Ordering::SeqCst);
        thread::sleep(SHORT_DEADLINE);
        StageOutcome::Reported("shared".to_string())
    };
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| outcomes.get_or_compute(Path::new("shared.knv"), compute));
        }
    });
    assert_eq!(computed.load(Ordering::SeqCst), 1);
}

#[test]
fn a_run_report_starts_from_the_shared_outcome() {
    let outcomes = SharedOutcomes::new();
    let path = Fixture::path_of("run/exit_ending_main.knv");
    outcomes.get_or_compute(&path, || StageOutcome::Reported("shared".to_string()));
    assert_eq!(outcomes.run_report(&path), "shared");
}

const PROGRAMS_BUILT_AT_ONCE: usize = 4;
const FILES_OF_AN_UNFINISHED_BUILD: usize = 10_000;
const LONGER_THAN_A_RUN_TAKES_TO_END: Duration = Duration::from_millis(500);
const HUNG_BUILD: Duration = RunFolder::LONGEST_WAIT_FOR_RUNNING_BUILDS.saturating_mul(6);
const WORKERS_OF_A_HUNG_RUN: usize = 2;

#[test]
fn a_program_that_ran_leaves_no_build_folder() {
    let program = NotingProgram::new();
    assert_eq!(program.report_of_finding_its_folder(), "true\n");
    assert!(!program.noted_folder().exists());
}

#[test]
fn a_run_report_that_panics_leaves_no_build_folder() {
    let program = NotingProgram::new();
    let report = panic::catch_unwind(AssertUnwindSafe(|| program.report_of_printing_no_text()));
    assert!(report.is_err(), "the program prints no text");
    assert!(!program.noted_folder().exists());
}

#[test]
fn programs_of_one_name_built_at_once_each_find_their_folder() {
    let find_folder = || NotingProgram::new().report_of_finding_its_folder();
    let reports: Vec<String> = thread::scope(|scope| {
        let runs: Vec<_> = (0..PROGRAMS_BUILT_AT_ONCE)
            .map(|_| scope.spawn(find_folder))
            .collect();
        runs.into_iter()
            .map(|run| run.join().expect("the program runs"))
            .collect()
    });
    assert_eq!(reports, vec!["true\n"; PROGRAMS_BUILT_AT_ONCE]);
}

#[test]
fn a_test_may_end_while_its_worker_still_writes_a_build_folder() {
    let (started, start) = mpsc::channel();
    thread::spawn(move || {
        let folder = ScratchFolder::named("unfinished");
        started.send(()).expect("the test awaits its worker");
        let every_file_written = (0..FILES_OF_AN_UNFINISHED_BUILD)
            .all(|file| fs::write(folder.path().join(file.to_string()), "").is_ok());
        if every_file_written {
            thread::park();
        }
    });
    start.recv().expect("the worker creates its folder");
}

#[test]
fn a_run_that_ends_before_its_workers_leaves_no_build_folder() {
    let run =
        TestBinaryProbe::of_test("a_test_may_end_while_its_worker_still_writes_a_build_folder");
    assert_eq!(run.temporary_files_left_behind(), 0);
}

#[test]
fn a_test_may_end_while_its_worker_still_creates_a_build_folder() {
    let (started, start) = mpsc::channel();
    thread::spawn(move || {
        let folder = RebuiltFolder::slow_to_delete();
        started.send(()).expect("the test awaits its worker");
        folder.rebuild_for(LONGER_THAN_A_RUN_TAKES_TO_END);
    });
    start.recv().expect("the worker creates its folder");
}

#[test]
fn a_run_that_ends_during_a_build_leaves_no_build_folder() {
    let run =
        TestBinaryProbe::of_test("a_test_may_end_while_its_worker_still_creates_a_build_folder");
    assert_eq!(run.temporary_files_left_behind(), 0);
}

#[test]
fn a_run_awaits_its_running_builds_no_longer_than_they_take() {
    let run =
        TestBinaryProbe::of_test("a_test_may_end_while_its_worker_still_creates_a_build_folder");
    let run_start = Instant::now();
    assert!(run.output().status.success());
    assert!(run_start.elapsed() < RunFolder::LONGEST_WAIT_FOR_RUNNING_BUILDS);
}

#[test]
#[ignore = "holds the exit of its test process, so only a child test binary runs it"]
fn a_test_may_end_while_its_worker_hangs_in_a_build() {
    let (started, start) = mpsc::channel();
    let hung_build_started = started.clone();
    thread::spawn(move || {
        RunFolder::of_process().kept_during(|| {
            hung_build_started
                .send(())
                .expect("the test awaits its worker");
            thread::sleep(HUNG_BUILD);
        });
    });
    thread::spawn(move || {
        let folder = RebuiltFolder::slow_to_delete();
        started.send(()).expect("the test awaits its worker");
        folder.rebuild_for(HUNG_BUILD);
    });
    for _ in 0..WORKERS_OF_A_HUNG_RUN {
        start.recv().expect("each worker starts its build");
    }
}

#[test]
fn a_run_that_ends_during_a_hung_build_exits_and_leaves_no_build_folder() {
    let run = TestBinaryProbe::of_test("a_test_may_end_while_its_worker_hangs_in_a_build");
    let run_start = Instant::now();
    assert_eq!(run.temporary_files_left_behind(), 0);
    let run_time = run_start.elapsed();
    assert!(run_time >= RunFolder::LONGEST_WAIT_FOR_RUNNING_BUILDS);
    assert!(run_time < HUNG_BUILD, "the run took {run_time:?}");
}

const SHORT_DEADLINE: Duration = Duration::from_millis(50);
const SLOW_FIXTURE: Duration = Duration::from_millis(500);
const MORE_FIXTURES_THAN_WORKERS: usize = 1024;

#[test]
#[should_panic(expected = "the fixture slow.knv ran longer than")]
fn a_fixture_past_its_deadline_fails_naming_the_fixture() {
    FixtureReports::compute_within(SHORT_DEADLINE, vec![PathBuf::from("slow.knv")], |_| {
        thread::sleep(SHORT_DEADLINE * 10);
        String::new()
    });
}

#[test]
fn a_fixture_past_its_deadline_stops_the_fixtures_still_waiting() {
    let started = Arc::new(AtomicUsize::new(0));
    let starts = Arc::clone(&started);
    let paths = (0..MORE_FIXTURES_THAN_WORKERS)
        .map(|index| PathBuf::from(format!("waiting{index}.knv")))
        .collect();
    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
        FixtureReports::compute_within(SHORT_DEADLINE, paths, move |_| {
            starts.fetch_add(1, Ordering::SeqCst);
            thread::sleep(SLOW_FIXTURE);
            String::new()
        })
    }));
    assert!(outcome.is_err(), "the slow fixtures pass their deadline");
    let started_by_the_deadline = started.load(Ordering::SeqCst);
    thread::sleep(SLOW_FIXTURE * 3);
    assert_eq!(started.load(Ordering::SeqCst), started_by_the_deadline);
}

#[test]
fn a_fixture_that_panics_stops_the_fixtures_still_waiting() {
    let started = Arc::new(AtomicUsize::new(0));
    let starts = Arc::clone(&started);
    let paths = (0..MORE_FIXTURES_THAN_WORKERS)
        .map(|index| PathBuf::from(format!("waiting{index}.knv")))
        .collect();
    let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
        FixtureReports::compute_within(SLOW_FIXTURE * 100, paths, move |_| {
            starts.fetch_add(1, Ordering::SeqCst);
            thread::sleep(SLOW_FIXTURE);
            panic!("each report fails")
        })
    }));
    assert!(outcome.is_err(), "the reports panic");
    let started_by_the_panic = started.load(Ordering::SeqCst);
    thread::sleep(SLOW_FIXTURE * 3);
    assert_eq!(started.load(Ordering::SeqCst), started_by_the_panic);
}

#[test]
fn a_worker_whose_fixture_panics_starts_no_other_fixture() {
    let started = AtomicUsize::new(0);
    let queue = FixtureQueue::new(vec![
        PathBuf::from("first.knv"),
        PathBuf::from("second.knv"),
    ]);
    queue.drain(&|_| {
        started.fetch_add(1, Ordering::SeqCst);
        panic!("each report fails")
    });
    assert_eq!(started.load(Ordering::SeqCst), 1);
}

#[test]
#[should_panic(expected = "the report of broken.knv fails")]
fn a_fixture_whose_report_panics_fails_with_its_panic() {
    FixtureReports::compute_within(SHORT_DEADLINE, vec![PathBuf::from("broken.knv")], |path| {
        panic!("the report of {} fails", path.display())
    });
}

#[test]
fn fixtures_within_their_deadline_keep_their_reports() {
    let path = PathBuf::from("quick.knv");
    let reports = FixtureReports::compute_within(SHORT_DEADLINE, vec![path.clone()], |path| {
        path.display().to_string()
    });
    assert_eq!(reports.report(&path), Some("quick.knv"));
}

#[test]
#[should_panic(expected = "no report for unlisted.knv")]
fn a_missing_report_that_no_list_leaves_out_fails_naming_the_fixture() {
    let reports = FixtureReports::compute_within(SHORT_DEADLINE, Vec::new(), |path| {
        path.display().to_string()
    });
    reports.report(&PathBuf::from("unlisted.knv"));
}

#[test]
fn a_fixture_the_list_leaves_out_has_no_report() {
    let mut paths = Vec::new();
    insta::glob!("fixtures/check/*.knv", |path| paths
        .push(PathBuf::from(path)));
    let slow = LeftOutFixtures::slow();
    let left_out: Vec<PathBuf> = paths
        .iter()
        .filter(|path| slow.leaves_out(path))
        .cloned()
        .collect();
    let reports = FixtureReports::compute_within(SHORT_DEADLINE, slow.kept(paths), |path| {
        path.display().to_string()
    })
    .leaving_out(slow);
    for path in &left_out {
        assert_eq!(reports.report(path), None);
    }
}

#[test]
fn exactly_one_check_fixture_is_left_out_as_slow() {
    let mut paths = Vec::new();
    insta::glob!("fixtures/check/*.knv", |path| paths
        .push(PathBuf::from(path)));
    let listed = paths.len();
    assert_eq!(listed - LeftOutFixtures::slow().kept(paths).len(), 1);
}

#[test]
fn each_explanation_erroneous_example_reports_its_code_first() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let shown = ExplanationExamples::check_written(ExplanationExamples::erroneous_first_codes)
        .filter(|(explanation, _)| !explanation.is_described());
    for (explanation, first_codes) in shown {
        assert!(
            !first_codes.is_empty(),
            "{} has no erroneous example",
            explanation.code()
        );
        for first in first_codes {
            assert_eq!(first.as_deref(), Some(explanation.code()));
        }
    }
}

#[test]
fn each_explanation_fix_builds_and_runs() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    for (explanation, failures) in
        ExplanationExamples::check_written(ExplanationExamples::fix_failures)
    {
        assert!(
            explanation.fix_count() > 0 || explanation.is_described(),
            "{} has no fix",
            explanation.code()
        );
        assert_eq!(failures, Vec::<String>::new());
    }
}

#[test]
#[should_panic(expected = "L0801 has none")]
fn a_lint_without_an_explanation_fails_the_error_page_check() {
    ExplanationExamples::without_an_error_page("L0801");
}

#[test]
fn a_code_outside_the_lints_needs_no_error_page_docstring() {
    assert!(ExplanationExamples::without_an_error_page("L0108").is_none());
}

#[test]
fn each_explanation_holds_one_example_heading() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    for (explanation, headings) in
        ExplanationExamples::check_written(ExplanationExamples::example_heading_count)
    {
        assert_eq!(
            headings,
            1,
            "{} must hold exactly one of `## Erroneous example` and `## Described example`",
            explanation.code()
        );
    }
}

#[test]
fn an_explanation_with_both_example_headings_counts_two() {
    let both = format!("{REPL_EXAMPLE}\n{DESCRIBED_EXAMPLE}");
    let explanation = ExplanationExamples::new("L0249", &both);
    assert_eq!(explanation.example_heading_count(), 2);
}

#[test]
fn each_explanation_that_describes_holds_no_runnable_example() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    for (explanation, fences) in
        ExplanationExamples::check_written(ExplanationExamples::described_fence_count)
    {
        assert_eq!(
            fences,
            0,
            "{} describes its example, so the tests do not run it: tag its fences `text`",
            explanation.code()
        );
    }
}

#[test]
fn a_knave_fence_under_a_described_example_counts_as_runnable() {
    let explanation = ExplanationExamples::new("L0108", DESCRIBED_EXAMPLE);
    assert!(explanation.is_described());
    assert_eq!(explanation.described_fence_count(), 1);
}

#[test]
fn each_explanation_example_is_laid_out() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    let mut mislaid = Vec::new();
    for (_, layouts) in ExplanationExamples::check_written(ExplanationExamples::layouts) {
        for skipped in layouts.skipped {
            eprintln!("not laid out, because `knave fmt` refuses it: {skipped}");
        }
        mislaid.extend(layouts.mislaid);
    }
    assert!(mislaid.is_empty(), "{}", mislaid.join("\n\n"));
}

#[test]
fn an_explanation_example_laid_out_otherwise_prints_its_layout() {
    let layouts = ExplanationExamples::new("L0201", MISLAID_EXAMPLE).layouts();
    assert_eq!(
        layouts.mislaid,
        vec![
            "erroneous example 0 of L0201 is not laid out as `knave fmt` lays it out. \
             Replace the block with:\n\n```knave\n(defn main () (println totl))\n```\n"
        ]
    );
}

#[test]
fn a_labeled_explanation_example_lays_out_each_file_under_its_label() {
    let layouts = ExplanationExamples::new("L0701", MISLAID_PROJECT_EXAMPLE).layouts();
    assert_eq!(
        layouts.mislaid,
        vec![
            "erroneous example 0 of L0701 is not laid out as `knave fmt` lays it out. \
             Replace the block with:\n\n```knave\n;; knave check\n;; project.knv\n\
             (defproject greeter)\n;; src/main.knv\n(defn main () (println 1))\n```\n"
        ]
    );
}

#[test]
fn a_prompt_explanation_example_lays_out_each_input_alone() {
    let layouts = ExplanationExamples::new("L0249", MISLAID_REPL_EXAMPLE).layouts();
    assert_eq!(
        layouts.mislaid,
        vec![
            "erroneous example 0 of L0249 is not laid out as `knave fmt` lays it out. \
             Replace the block with:\n\n```knave\n;; knave repl\n(def total 1)\n\
             (+ total 1)\n```\n"
        ]
    );
}

#[test]
fn an_explanation_example_that_fmt_cannot_read_is_skipped() {
    let layouts = ExplanationExamples::new("L0101", UNREADABLE_EXAMPLE).layouts();
    assert!(layouts.mislaid.is_empty());
    assert_eq!(
        layouts.skipped,
        vec!["erroneous example 0 of L0101: error[L0101]: this list is never closed"]
    );
}

#[test]
fn an_explanation_example_that_only_warns_reports_its_warning_code() {
    let explanation = ExplanationExamples::new("L0217", SECOND_TRAIT_PATH_EXAMPLE);
    assert_eq!(
        explanation.erroneous_first_codes(),
        vec![Some("L0217".to_string())]
    );
}

#[test]
fn an_explanation_example_that_only_emit_rejects_reports_the_emit_code() {
    let explanation = ExplanationExamples::new("L0601", MISSING_MAIN_EXAMPLE);
    assert_eq!(
        explanation.erroneous_first_codes(),
        vec![Some("L0601".to_string())]
    );
}

#[test]
fn an_explanation_example_labeled_with_files_runs_as_a_project() {
    let explanation = ExplanationExamples::new("L0701", PROJECT_EXAMPLE);
    assert_eq!(
        explanation.erroneous_first_codes(),
        vec![Some("L0701".to_string())]
    );
}

#[test]
fn an_explanation_example_labeled_with_a_command_runs_it() {
    let explanation = ExplanationExamples::new("L0249", REPL_EXAMPLE);
    assert_eq!(
        explanation.erroneous_first_codes(),
        vec![Some("L0249".to_string())]
    );
}

#[test]
#[should_panic(expected = "text above its first file label")]
fn an_explanation_example_with_text_above_its_first_file_label_is_refused() {
    ExplanationExamples::new("L0701", TEXT_ABOVE_FILES_EXAMPLE).erroneous_first_codes();
}

#[test]
fn a_panicking_check_fails_only_when_its_explanation_is_reached() {
    let explanations = [REPL_EXAMPLE, TEXT_ABOVE_FILES_EXAMPLE]
        .map(|text| ExplanationExamples::new("L0701", text))
        .into();
    let mut checked =
        ExplanationExamples::check_each(explanations, ExplanationExamples::erroneous_first_codes);
    assert!(checked.next().is_some());
    let payload = panic::catch_unwind(AssertUnwindSafe(|| checked.next().is_some()))
        .expect_err("the check of the second explanation panics");
    let report = payload
        .downcast_ref::<String>()
        .expect("the panic has a message");
    assert!(report.contains("text above its first file label"));
}

#[test]
fn a_panicking_check_prints_its_report_once() {
    let output = RunEnvironment::cleared_test_binary()
        .args([
            "a_panicking_check_fails_only_when_its_explanation_is_reached",
            "--exact",
            "--nocapture",
        ])
        .output()
        .expect("the test binary starts");
    let errors = String::from_utf8_lossy(&output.stderr);
    let reports = errors.matches("text above its first file label").count();
    assert_eq!(reports, 1, "{errors}");
}

#[test]
fn explanations_are_checked_off_the_calling_thread() {
    let explanations = vec![ExplanationExamples::new("L0249", REPL_EXAMPLE)];
    let checking_threads: Vec<_> =
        ExplanationExamples::check_each(explanations, |_| thread::current().id())
            .map(|(_, checking_thread)| checking_thread)
            .collect();
    assert!(!checking_threads.contains(&thread::current().id()));
}

#[test]
fn an_explanation_example_with_ordinary_comments_reads_as_one_file() {
    let explanation = ExplanationExamples::new("L0201", COMMENTED_EXAMPLE);
    assert_eq!(
        explanation.erroneous_first_codes(),
        vec![Some("L0201".to_string())]
    );
}

#[test]
fn an_explanation_fix_that_rustc_refuses_fails_its_run() {
    let explanation = ExplanationExamples::new("rustc-refusal", BORROW_ACROSS_MOVE_FIX);
    assert_eq!(explanation.fix_failures().len(), 1);
}

#[test]
fn an_explanation_fix_that_exits_nonzero_fails_its_run() {
    let explanation = ExplanationExamples::new("nonzero-exit", FAILING_EXIT_FIX);
    assert_eq!(explanation.fix_failures().len(), 1);
}

#[test]
fn each_explanation_leaves_the_diagnostic_wording_to_its_problems_type() {
    HeavyTestRun::of(&StageRun::from_process()).enforce();
    for (explanation, titles) in
        ExplanationExamples::check_written(ExplanationExamples::restated_titles)
    {
        assert_eq!(
            titles,
            Vec::<String>::new(),
            "{} restates its diagnostic",
            explanation.code()
        );
    }
}

#[test]
fn an_explanation_that_quotes_its_own_title_restates_it() {
    let explanation = ExplanationExamples::new("L0201", TITLE_QUOTING_EXPLANATION);
    assert_eq!(
        explanation.restated_titles(),
        vec!["cannot find `distnce` in this scope".to_string()]
    );
}

#[test]
fn an_explanation_that_quotes_its_warning_title_restates_it() {
    let explanation = ExplanationExamples::new("L0217", WARNING_TITLE_QUOTING_EXPLANATION);
    assert_eq!(
        explanation.restated_titles(),
        vec!["`printable` binds the Rust trait that `display` already binds".to_string()]
    );
}

#[test]
fn an_explanation_may_quote_the_title_of_another_code() {
    let explanation = ExplanationExamples::new("L0501", TITLE_QUOTING_EXPLANATION);
    assert_eq!(explanation.restated_titles(), Vec::<String>::new());
}

struct ProjectLintFixtures {
    project_file: String,
}

impl ProjectLintFixtures {
    fn new() -> Self {
        Self {
            project_file: Language::project_file_name(),
        }
    }

    fn is_fixture(&self, path: &Path) -> bool {
        path.file_name() != Some(self.project_file.as_ref())
    }

    fn reports(&self, fixtures: &str) -> FixtureReports {
        let mut paths = Vec::new();
        insta::glob!(fixtures, |path| if self.is_fixture(path) {
            paths.push(PathBuf::from(path))
        });
        FixtureGlob::from_environment().assert_kept(&paths);
        FixtureReports::compute(paths, |path| LintFixture::load(path).report())
    }
}

struct GeneratedLint;

impl GeneratedLint {
    const DEEPEST_NESTING: usize = Form::SOURCE_NESTING_LIMIT - Self::DEFN_AND_LET;
    const DEFN_AND_LET: usize = 2;
    const WIDEST_PARAMETERS: usize = 3_999;
    const LONGEST_CHAIN: usize = 3_999;
    const WIDEST_USE: usize = 4_000;

    fn report(name: &str, text: String) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/lint")
            .join(name);
        FrontEndStack::run(|| LintFixture::of_text(&path, text).report())
    }

    fn report_beside(name: &str, text: String, module: (&str, String)) -> String {
        let (module_path, module_text) = module;
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("generated_lint");
        let module_file = directory.join(module_path);
        fs::create_dir_all(module_file.parent().expect("a module has a directory"))
            .expect("the generated directory is writable");
        fs::write(&module_file, module_text).expect("the generated module is writable");
        let path = directory.join(name);
        FrontEndStack::run(|| LintFixture::of_text(&path, text).report())
    }
}

#[test]
fn reference_examples_print_their_shown_output() {
    let failures: Vec<String> = ReferencePage::written()
        .iter()
        .flat_map(ReferencePage::output_failures)
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn reference_examples_are_laid_out() {
    let mislaid: Vec<String> = ReferencePage::written()
        .iter()
        .flat_map(ReferencePage::mislaid_examples)
        .collect();
    assert!(mislaid.is_empty(), "{}", mislaid.join("\n\n"));
}

#[test]
fn reference_prelude_links_name_a_documented_term() {
    let prelude = PreludePages::written();
    let broken: Vec<String> = ReferencePage::written()
        .iter()
        .flat_map(|page| page.broken_prelude_links(&prelude))
        .collect();
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn reference_example_of_other_output_shows_both_outputs() {
    let page = ReferencePage::new("sample", REFERENCE_PAGE_OF_OTHER_OUTPUT);
    assert_eq!(
        page.output_failures(),
        vec!["sample example 0 shows this output:\n2\n\nbut prints:\n1\n"]
    );
}

#[test]
fn reference_example_without_output_asks_for_it() {
    let page = ReferencePage::new("sample", REFERENCE_PAGE_WITHOUT_OUTPUT);
    assert_eq!(
        page.output_failures(),
        vec!["sample example 0 shows no output: put a `text` block of what it prints after it"]
    );
}

#[test]
fn reference_example_laid_out_otherwise_prints_its_layout() {
    let page = ReferencePage::new("sample", REFERENCE_PAGE_OF_MISLAID_EXAMPLE);
    assert_eq!(
        page.mislaid_examples(),
        vec![
            "sample example 0 is not laid out as `knave fmt` lays it out. Replace the block \
             with:\n\n(defn main () (println 1))\n"
        ]
    );
}

#[test]
fn reference_link_to_an_undocumented_term_names_the_link() {
    let page = ReferencePage::new("sample", REFERENCE_PAGE_OF_UNDEFINED_TERM);
    assert_eq!(
        page.broken_prelude_links(&PreludePages::written()),
        vec!["sample links to /docs/prelude/syntax/#lett, which no prelude page defines"]
    );
}

#[test]
fn reference_example_that_knave_fmt_refuses_reports_the_refusal() {
    let page = ReferencePage::new("sample", REFERENCE_PAGE_OF_UNREADABLE_EXAMPLE);
    let mislaid = page.mislaid_examples();
    assert_eq!(mislaid.len(), 1);
    assert!(
        mislaid[0].starts_with("sample example 0: error["),
        "{}",
        mislaid[0]
    );
}

#[test]
fn reference_pages_never_name_the_form_that_let_expands_to() {
    let naming: Vec<String> = ReferencePage::written()
        .iter()
        .filter(|page| page.names_word(KernelForm::Local.name()))
        .map(|page| page.name().to_string())
        .collect();
    assert!(
        naming.is_empty(),
        "{naming:?} name the form that `let` expands to"
    );
}

#[test]
fn reference_page_names_a_word_only_as_a_whole_word() {
    let naming = ReferencePage::new("sample", REFERENCE_PAGE_NAMING_LOCAL);
    let longer = ReferencePage::new("sample", REFERENCE_PAGE_NAMING_A_LONGER_WORD);
    assert!(naming.names_word(KernelForm::Local.name()));
    assert!(!longer.names_word(KernelForm::Local.name()));
}

#[test]
fn reference_index_links_each_page_and_only_pages() {
    let mismatches = ReferenceIndex::written().link_mismatches(&ReferencePage::written());
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

#[test]
fn reference_index_names_an_unlinked_page_and_a_link_without_a_page() {
    let pages = [
        ReferencePage::new(ReferencePages::INDEX_SOURCE, REFERENCE_INDEX_OF_ONE_PAGE),
        ReferencePage::new("bindings", ""),
        ReferencePage::new("traits", ""),
    ];
    assert_eq!(
        ReferenceIndex::new(REFERENCE_INDEX_OF_ONE_PAGE).link_mismatches(&pages),
        vec![
            "the index has no link to `reference/traits.md`",
            "the index links `reference/types.md`, which is no page",
        ]
    );
}

#[test]
fn reference_example_without_a_closing_fence_names_the_example() {
    let page = ReferencePage::new("sample", REFERENCE_PAGE_OF_UNCLOSED_EXAMPLE);
    let unclosed = "sample example 0 has no closing fence: end the example with a line that holds \
                    only ```";
    assert_eq!(page.output_failures(), vec![unclosed]);
    assert_eq!(page.mislaid_examples(), vec![unclosed]);
}

#[test]
fn reference_links_from_the_language_guide_name_a_heading() {
    let broken = GuideLinks::written().broken(&ReferencePage::written());
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}

#[test]
fn reference_link_from_the_guide_resolves_to_each_heading_level() {
    let pages = [ReferencePage::new("sample", REFERENCE_PAGE_OF_TWO_HEADINGS)];
    assert!(
        GuideLinks::new(GUIDE_LINKING_TWO_HEADINGS)
            .broken(&pages)
            .is_empty()
    );
}

#[test]
fn reference_link_from_the_guide_to_a_renamed_heading_names_the_link() {
    let pages = [ReferencePage::new("sample", REFERENCE_PAGE_OF_TWO_HEADINGS)];
    assert_eq!(
        GuideLinks::new(GUIDE_LINKING_RENAMED_HEADING).broken(&pages),
        vec![
            "docs/language.md links to `sample.md#change-a-name-with-set`, which names no heading \
             of a reference page",
            "docs/language.md links to `missing.md`, which names no heading of a reference page",
        ]
    );
}

const SMALL_CHECK_FIXTURE_BY_WILDCARD: &str = "**/malformed_enum.kn?";
const SMALL_CHECK_FIXTURE_BY_NAME: &str = "**/malformed_enum.knv";
const NO_FIXTURE_BY_NAME: &str = "**/no_such_fixture.knv";

#[test]
fn a_heavy_stage_test_off_github_without_an_override_is_refused() {
    let environment = RunEnvironment {
        on_github_actions: false,
        owner_override: false,
    };
    let glob = FixtureGlob::of(None);
    assert_eq!(
        HeavyTestRun::within(environment, &glob).admission(),
        Admission::Refused
    );
}

#[test]
fn a_heavy_stage_test_on_the_owner_override_runs_and_says_so() {
    let environment = RunEnvironment {
        on_github_actions: false,
        owner_override: true,
    };
    let glob = FixtureGlob::of(None);
    assert_eq!(
        HeavyTestRun::within(environment, &glob).admission(),
        Admission::OnOwnerOverride
    );
}

#[test]
fn a_heavy_stage_test_on_github_actions_runs() {
    let environment = RunEnvironment {
        on_github_actions: true,
        owner_override: false,
    };
    let glob = FixtureGlob::of(None);
    assert_eq!(
        HeavyTestRun::within(environment, &glob).admission(),
        Admission::Allowed
    );
}

#[test]
fn a_glob_that_names_fixtures_lets_a_heavy_stage_test_run_locally() {
    let environment = RunEnvironment {
        on_github_actions: false,
        owner_override: false,
    };
    let glob = FixtureGlob::of(Some("**/a.knv;**/b.knv".to_string()));
    assert_eq!(
        HeavyTestRun::within(environment, &glob).admission(),
        Admission::Allowed
    );
}

#[test]
fn a_glob_with_a_metacharacter_in_a_file_name_names_no_fixture() {
    for glob in [
        "**/a.knv;**/vector_*.knv",
        "**/a.kn?",
        "**/[ab].knv",
        "**/{a,b}.knv",
        "",
    ] {
        assert!(!FixtureGlob::of(Some(glob.to_string())).narrows(), "{glob}");
    }
    assert!(FixtureGlob::of(Some("check/a.knv".to_string())).narrows());
    assert!(!FixtureGlob::of(Some("check/*/a.knv".to_string())).narrows());
}

#[test]
fn a_glob_that_does_not_compile_names_no_fixture() {
    for glob in ["**/{a.knv", "**/[x/b.knv", "**/{a/b.knv"] {
        assert!(!FixtureGlob::of(Some(glob.to_string())).narrows(), "{glob}");
    }
}

#[test]
fn a_set_glob_reports_how_many_fixtures_it_kept() {
    let glob = FixtureGlob::of(Some(SMALL_CHECK_FIXTURE_BY_NAME.to_string()));
    assert_eq!(
        glob.kept_line(1, "check_fixtures").as_deref(),
        Some("INSTA_GLOB_FILTER kept 1 fixtures in check_fixtures")
    );
    assert_eq!(FixtureGlob::of(None).kept_line(3, "check_fixtures"), None);
}

#[test]
#[should_panic(expected = "INSTA_GLOB_FILTER keeps no fixture")]
fn a_set_glob_that_keeps_no_fixture_fails_the_stage() {
    FixtureGlob::of(Some(NO_FIXTURE_BY_NAME.to_string())).assert_kept(&[]);
}

#[test]
fn an_unset_glob_lets_a_stage_keep_no_fixture() {
    FixtureGlob::of(None).assert_kept(&[]);
}

#[test]
fn a_stage_run_without_a_filter_is_not_light() {
    let skipping = ["--skip", "check_fixtures", "--skip", "each_explanation_"].map(String::from);
    let run = StageRun::of(TestArguments::of(skipping), FixtureGlob::of(None));
    assert!(!run.narrows());
}

#[test]
fn a_stage_filter_that_selects_a_heavy_test_is_not_light() {
    for filter in ["fixtures", "_", "", "prelude", "explanation"] {
        let run = StageRun::of(
            TestArguments::of([filter.to_string()]),
            FixtureGlob::of(None),
        );
        assert!(!run.narrows(), "{filter:?}");
    }
}

#[test]
fn a_stage_filter_that_selects_only_light_tests_is_light() {
    for arguments in [vec!["expand_fixtures"], vec!["lint_fixtures", "--exact"]] {
        let arguments = TestArguments::of(arguments.into_iter().map(String::from));
        assert!(StageRun::of(arguments, FixtureGlob::of(None)).narrows());
    }
}

#[test]
fn a_check_substring_filter_with_a_naming_glob_is_light() {
    let arguments = TestArguments::of(["check_fixtures".to_string()]);
    let glob = FixtureGlob::of(Some(SMALL_CHECK_FIXTURE_BY_NAME.to_string()));
    assert!(StageRun::of(arguments, glob).narrows());
}

#[test]
fn several_light_substring_filters_are_not_light() {
    let arguments = TestArguments::of(["expand", "lint", "corpus"].map(String::from));
    assert!(!StageRun::of(arguments, FixtureGlob::of(None)).narrows());
}

#[test]
fn several_light_filters_under_exact_are_light() {
    let arguments =
        TestArguments::of(["expand_fixtures", "lint_fixtures", "--exact"].map(String::from));
    assert!(StageRun::of(arguments, FixtureGlob::of(None)).narrows());
}

#[test]
fn the_heavy_test_lists_name_every_heavy_stage_test() {
    let source = StageTestSource::read();
    let mut heavy = source.heavy_test_names();
    heavy.sort_unstable();
    let mut listed = StageRun::heavy_tests();
    listed.sort_unstable();
    assert_eq!(heavy, listed);
}

#[test]
fn each_fixture_and_explanation_test_opens_with_the_guard() {
    let source = StageTestSource::read();
    for test in source.guarded_test_names() {
        assert!(
            source.opens_with_guard(test),
            "{test} does not open with the guard"
        );
    }
}

#[test]
fn an_explanation_filter_with_a_naming_glob_is_not_light() {
    let arguments = TestArguments::of(["explanation".to_string()]);
    let glob = FixtureGlob::of(Some(SMALL_CHECK_FIXTURE_BY_NAME.to_string()));
    assert!(!StageRun::of(arguments, glob).narrows());
}

#[test]
fn a_run_without_a_filter_is_not_light_even_with_a_naming_glob() {
    let glob = FixtureGlob::of(Some(SMALL_CHECK_FIXTURE_BY_NAME.to_string()));
    assert!(!StageRun::of(TestArguments::of(Vec::new()), glob).narrows());
}

#[test]
fn a_heavy_fixture_filter_with_a_naming_glob_is_light() {
    let arguments = TestArguments::of(["check_fixtures".to_string(), "--exact".to_string()]);
    let glob = FixtureGlob::of(Some(SMALL_CHECK_FIXTURE_BY_NAME.to_string()));
    assert!(StageRun::of(arguments, glob).narrows());
}

#[test]
fn a_local_heavy_stage_test_stops_before_any_fixture_with_the_refusal() {
    let output = TestBinaryProbe::of_test("check_fixtures").output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{errors}");
    assert_eq!(errors.matches(HeavyTestRun::REFUSAL).count(), 1, "{errors}");
}

#[test]
fn the_owner_override_probe_prints_one_notice() {
    let output = TestBinaryProbe::of_test("check_fixtures")
        .on_owner_override()
        .narrowed_by(SMALL_CHECK_FIXTURE_BY_WILDCARD)
        .output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    assert_eq!(
        errors.matches(&HeavyTestRun::override_notice()).count(),
        1,
        "{errors}"
    );
}

#[test]
fn a_local_heavy_stage_test_narrowed_to_named_fixtures_runs_and_counts_them() {
    let output = TestBinaryProbe::of_test("check_fixtures")
        .narrowed_by(SMALL_CHECK_FIXTURE_BY_NAME)
        .output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    assert!(
        !errors.contains(&HeavyTestRun::override_notice()),
        "{errors}"
    );
    assert!(
        errors.contains("INSTA_GLOB_FILTER kept 1 fixtures in check_fixtures"),
        "{errors}"
    );
}

#[test]
fn a_named_glob_that_keeps_no_fixture_fails_the_stage_run() {
    let output = TestBinaryProbe::of_test("check_fixtures")
        .narrowed_by(NO_FIXTURE_BY_NAME)
        .output();
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(!output.status.success(), "{report}");
    assert!(
        report.contains("INSTA_GLOB_FILTER keeps no fixture"),
        "{report}"
    );
}
