use crate::support::lints::linted_project::LintedProject;
use crate::support::programs::MISTYPED_SUM;

#[test]
fn lint_prints_each_lint_that_every_other_command_keeps_silent() {
    let sandbox = LintedProject::with_every_reported_lint("lint", "");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    for code in LintedProject::LINT_CODES {
        let heading = format!("warning[{code}]");
        assert_eq!(stderr.matches(&heading).count(), 1, "{stderr}");
    }
}

#[test]
fn check_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("check", |sandbox| sandbox.compiler(&["check"]));
}

#[test]
fn check_prints_no_lint_beside_an_error() {
    let sandbox = LintedProject::with_an_unreachable_arm("check_error", "")
        .with_file("src/main.knv", &format!("(use shapes)\n\n{MISTYPED_SUM}"));
    let stderr = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0401]"), "{stderr}");
    assert!(!stderr.contains("[L08"), "{stderr}");
}

#[test]
fn build_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("build", |sandbox| sandbox.compiler(&["build"]));
}

#[test]
fn run_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("run", |sandbox| sandbox.compiler(&["run"]));
}

#[test]
fn test_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("test", |sandbox| sandbox.compiler(&["test"]));
}

#[test]
fn task_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("task", |sandbox| {
        sandbox.compiler(&["task", "show"])
    });
}

#[test]
fn task_prints_no_lint_beside_an_error() {
    let sandbox = LintedProject::with_a_failing_task("task_error", "");
    let task = sandbox.compiler(&["task", "show"]);
    let stderr = task.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0401]"), "{stderr}");
    assert!(!stderr.contains("[L08"), "{stderr}");
}

#[test]
fn the_listing_of_tasks_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("tasks", |sandbox| sandbox.compiler(&["task"]));
}

#[test]
fn eval_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("eval", |sandbox| {
        let form = "(match 3 (_ (name-of 1)) (_ \"never\"))";
        sandbox.compiler(&["eval", LintedProject::SHAPES, form])
    });
}

#[test]
fn repl_prints_no_lint_and_accepts_each_definition() {
    LintedProject::assert_silent_at_every_level("repl", |sandbox| {
        let session = "(defn pick (x) (match x (_ 41) (_ 2)))\n(pick 7)\n";
        let repl = sandbox.compiler_reading(session, &["repl"]);
        assert_eq!(repl.stdout(), "41\n");
        repl
    });
}

#[test]
fn repl_replaces_a_function_by_one_with_a_denied_lint() {
    let sandbox =
        LintedProject::with_an_unreachable_arm("repl_replacing", " (lints (unreachable-arm deny))");
    let session = "(defn f () 1)\n(defn f () (match 3 (_ 2) (_ 4)))\n(f)\n";
    let repl = sandbox.compiler_reading(session, &["repl"]);
    assert_eq!(repl.assert_silent_success().stdout(), "2\n");
}

#[test]
fn emit_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("emit", |sandbox| {
        sandbox.compiler(&["emit", "src/main.knv"])
    });
}

#[test]
fn types_prints_no_lint() {
    LintedProject::assert_silent_at_every_level("types", |sandbox| {
        sandbox.compiler(&["types", "src/main.knv"])
    });
}

#[test]
fn doc_prints_no_lint_beside_a_type() {
    LintedProject::assert_silent_at_every_level("doc", |sandbox| {
        sandbox.compiler(&["doc", "--types", "--file", LintedProject::SHAPES, "name-of"])
    });
}
