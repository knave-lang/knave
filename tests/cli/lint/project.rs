use knave::language::Language;

use crate::support::expected_diagnostics::UNREADABLE_ENTRY;
use crate::support::exporting_project::ExportingProject;
use crate::support::library_project::LibraryProject;
use crate::support::programs::UNUSED_BINDING;
use crate::support::projects::{
    DOCUMENTED_PROJECT, PROJECT, TASK_PROJECT, TASK_WITH_A_PLACEHOLDER_LINK,
};
use crate::support::sandbox::Sandbox;
use crate::support::shelf_library::{MISTYPED_SHELF_ENTRY, MISTYPED_SHELF_LIBRARY, SHELF_PROJECT};
use crate::support::snapshots::assert_snapshot;

const UNCLOSED_SHELF_LIBRARY: &str = "(export shelve)\n\n(defn shelve (count)\n";
const UNUSED_BINDING_SHELF_LIBRARY: &str =
    "(export shelve)\n\n(defn shelve (count) (let (unused 1) (* 2 count)))\n";
const UNBOUND_NAME_AFTER_PRELUDE_MODULE: &str = "(use prelude/text println)\n(use prelude use def fn)\n\n(def main (fn () (println missing)))\n";

#[test]
fn lint_exits_one_on_a_lint_that_the_task_tree_prints() {
    let sandbox = Sandbox::admitted("lint_task_lint")
        .with_file(&Language::project_file_name(), "(defproject chores)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("tasks/chores.knv", TASK_WITH_A_PLACEHOLDER_LINK);
    let lint = sandbox.compiler(&["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("warning[L0802]"), "{stderr}");
}

#[test]
fn lint_exits_as_check_does_on_a_project_whose_task_has_an_error() {
    let sandbox = Sandbox::admitted("lint_task_error")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/main.knv", UNUSED_BINDING)
        .with_file("tasks/serve.knv", "(deftask serve () (+ 1 \"2\"))\n");
    let lint = sandbox.compiler(&["lint"]);
    let check = sandbox.compiler(&["check"]);
    assert_eq!(lint.output.status.code(), check.output.status.code());
    assert_ne!(check.output.status.code(), Some(0));
}

#[test]
fn lint_reports_a_missing_export() {
    let lint = ExportingProject::of(
        "lint_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["lint"]);
    assert!(lint.assert_exit_code(1).stderr().contains("error[L0367]"));
}

#[test]
fn lint_prints_the_tasks_diagnostics_beside_a_missing_export() {
    let lint = ExportingProject::of(
        "lint_tasks_beside_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .with_file(
        "tasks/spare.knv",
        "(deftask spare () (let (unused 1) (println \"spare\")))\n",
    )
    .compiler(&["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    let codes = ["error[L0367]", "warning[L0801]"];
    assert_eq!(
        codes.map(|code| stderr.contains(code)),
        [true, true],
        "{stderr}"
    );
}

#[test]
fn lint_without_an_unwritten_entry_lints_the_tasks_alone() {
    ExportingProject::of("lint_tasks_without_entry", TASK_PROJECT)
        .compiler(&["lint"])
        .assert_exit_code(0);
}

#[test]
fn lint_reports_an_unused_binding_in_a_library_project() {
    let lint = LibraryProject::of(
        "library_project_unused_binding",
        UNUSED_BINDING_SHELF_LIBRARY,
    )
    .compiler(&["lint"]);
    assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_reads_an_unreadable_entry_once() {
    let sandbox = Sandbox::admitted("lint_unreadable_entry")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_unreadable_entry();
    for arguments in [&["lint"][..], &["lint", "src/main.knv"]] {
        let lint_errors = sandbox.compiler(arguments).assert_exit_code(2).stderr();
        assert_eq!(
            lint_errors.matches(UNREADABLE_ENTRY).count(),
            1,
            "{lint_errors}"
        );
    }
}

#[test]
fn lint_with_a_written_entry_that_names_no_file_exits_as_check_does() {
    for library in [MISTYPED_SHELF_LIBRARY, UNCLOSED_SHELF_LIBRARY] {
        let sandbox = Sandbox::admitted("lint_missing_written_entry")
            .with_file(
                &Language::project_file_name(),
                "(defproject shelf :entry \"src/app.knv\")\n",
            )
            .with_file("src/lib.knv", library);
        sandbox.compiler(&["check"]).assert_exit_code(2);
        sandbox.compiler(&["lint"]).assert_exit_code(2);
    }
}

#[test]
fn lint_exits_with_the_first_failing_program_as_check_does() {
    let sandbox = Sandbox::admitted("lint_first_failing_program")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("src/main.knv", MISTYPED_SHELF_ENTRY)
        .with_unreadable_file("src/lib.knv");
    sandbox.compiler(&["check"]).assert_exit_code(1);
    sandbox.compiler(&["lint"]).assert_exit_code(1);
}

#[test]
fn lint_of_a_task_file_reports_a_task_defined_twice() {
    let lint = Sandbox::with_tasks("lint_task_file_duplicate")
        .with_file(
            "tasks/twice.knv",
            "(deftask serve () (println \"a\"))\n(deftask serve () (println \"b\"))\n",
        )
        .compiler(&["lint", "tasks/twice.knv"]);
    lint.assert_exit_code(1);
    assert!(lint.stderr().contains("error[L0356]"), "{}", lint.stderr());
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
