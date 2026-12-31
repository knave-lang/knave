use crate::support::programs::PRELUDE_MODULE_BEFORE_PRELUDE;
use crate::support::projects::{PROJECT, PROJECT_WITH_UNKNOWN_KEY};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const PRELUDE_NAMED_ENTRY: &str = "(use prelude use def fn)\n(use prelude/text println)\n\n(def main (fn () (println \"hello\")))\n";

#[test]
fn check_defaults_to_the_project_entry() {
    let sandbox = Sandbox::admitted("project_check").with_project(PROJECT);
    sandbox.compiler(&["check"]).assert_silent_success();
}

#[test]
fn check_of_a_project_file_named_like_a_prelude_module_imports_the_prelude_module() {
    let sandbox = Sandbox::admitted("project_prelude_named_entry")
        .with_project(PROJECT)
        .with_file("src/prelude/text.knv", PRELUDE_NAMED_ENTRY);
    sandbox
        .compiler(&["check", "src/prelude/text.knv"])
        .assert_silent_success();
}

#[test]
fn check_of_an_entry_named_like_a_prelude_module_may_import_that_module_first() {
    let sandbox = Sandbox::admitted("prelude_named_entry_import_order")
        .with_project(PROJECT)
        .with_file("src/prelude/text.knv", PRELUDE_MODULE_BEFORE_PRELUDE);
    sandbox
        .compiler(&["check", "src/prelude/text.knv"])
        .assert_silent_success();
}

#[test]
fn check_resolves_use_from_the_source_root_for_a_module_in_a_subdirectory() {
    let sandbox = Sandbox::admitted("project_module").with_project(PROJECT);
    sandbox
        .compiler(&["check", "src/text/shout.knv"])
        .assert_silent_success();
}

#[test]
fn a_command_without_a_file_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("project_missing");
    let check = sandbox.compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn a_project_file_error_stops_the_command() {
    let sandbox = Sandbox::admitted("project_error").with_project(PROJECT_WITH_UNKNOWN_KEY);
    let check = sandbox.compiler(&["check", "src/main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn run_tests_from_a_program_main_checks_only_project_examples() {
    let sandbox = Sandbox::admitted("own_runner_check").with_fixture_tree("libraries");
    sandbox
        .compiler_in("own-runner-app", &["check"])
        .assert_exit_code(0);
}
