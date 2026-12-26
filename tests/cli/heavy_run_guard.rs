use std::process::Output;

use crate::support::exact_name::ExactName;
use crate::support::heavy_run::{HeavyTestRun, Narrowing, RunEnvironment, TestArguments};

#[test]
fn a_cli_run_without_exact_names_no_test() {
    for arguments in [
        vec!["--test-threads", "4", "--skip", "fmt", "--quiet"],
        vec!["_"],
        vec!["doc"],
        vec!["doc", "--", "--exact"],
    ] {
        let arguments = arguments.into_iter().map(String::from);
        assert!(!ExactName::of(TestArguments::of(arguments)).narrows());
    }
}

#[test]
fn a_cli_filter_with_exact_names_one_test() {
    let arguments = ["fmt_lays_out", "--exact"].map(String::from);
    assert!(ExactName::of(TestArguments::of(arguments)).narrows());
}

#[test]
fn a_one_character_cli_filter_with_exact_names_one_test() {
    let arguments = ["e", "--exact"].map(String::from);
    assert!(ExactName::of(TestArguments::of(arguments)).narrows());
}

struct WholeCliRun;

impl WholeCliRun {
    const SMALL_SUBSTRING: &str = "help_lists_every_command";

    fn output() -> Output {
        RunEnvironment::cleared_test_binary()
            .arg(Self::SMALL_SUBSTRING)
            .output()
            .expect("the test binary starts")
    }
}

#[test]
fn a_local_cli_run_without_exact_stops_with_the_refusal() {
    let output = WholeCliRun::output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{errors}");
    assert_eq!(errors.matches(HeavyTestRun::REFUSAL).count(), 1, "{errors}");
}
