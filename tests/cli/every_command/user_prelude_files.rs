use knave::language::Language;

use crate::support::programs::UNUSED_BINDING;
use crate::support::projects::PROJECT;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const PRELUDE_MODULE_BEFORE_PRELUDE: &str = "(use prelude/text println)\n(use prelude use def fn)\n\n(def main (fn () (println \"hello\")))\n";
const UNBOUND_NAME_AFTER_PRELUDE_MODULE: &str = "(use prelude/text println)\n(use prelude use def fn)\n\n(def main (fn () (println missing)))\n";

#[test]
fn each_stage_command_takes_a_user_prelude_entry_that_imports_a_prelude_module_first() {
    let sandbox = Sandbox::admitted("user_prelude_entry_import_order")
        .with_project(PROJECT)
        .with_file("src/prelude/hints.knv", PRELUDE_MODULE_BEFORE_PRELUDE);
    for command in ["check", "emit", "expand", "types"] {
        let outcome = sandbox.compiler(&[command, "src/prelude/hints.knv"]);
        outcome.assert_exit_code(0);
        assert_eq!(outcome.stderr(), "", "{command}");
    }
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
fn lint_reports_an_unbound_name_of_a_project_with_only_a_user_prelude_file() {
    let sandbox = Sandbox::admitted("lint_only_user_prelude")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/prelude/hints.knv", UNBOUND_NAME_AFTER_PRELUDE_MODULE);
    assert_snapshot!(sandbox.compiler(&["lint"]).transcript());
}

#[test]
fn lint_reports_a_user_prelude_file_beside_the_project_entry() {
    let sandbox = Sandbox::admitted("lint_user_prelude_beside_entry")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/main.knv", UNUSED_BINDING)
        .with_file("src/prelude/hints.knv", UNBOUND_NAME_AFTER_PRELUDE_MODULE);
    assert_snapshot!(sandbox.compiler(&["lint"]).transcript());
}
