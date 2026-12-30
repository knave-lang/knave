use crate::support::lints::linted_project::LintedProject;
use crate::support::programs::MISTYPED_SUM;

const DENIED: &str = " (lints (unreachable-arm deny))";

#[test]
fn lint_of_a_path_prints_no_lint_of_a_module_that_a_task_loads_from_outside_it() {
    for (name, section) in [("path_default", ""), ("path_deny", DENIED)] {
        LintedProject::with_an_unreachable_arm(name, section)
            .compiler(&["lint", "tests"])
            .assert_silent_success();
    }
}

#[test]
fn lint_of_a_path_prints_a_warning_that_is_no_lint_of_a_module_that_a_task_loads_from_outside_it() {
    let sandbox = LintedProject::with_an_unreachable_arm("path_task_warning", "").with_file(
        "src/shapes.knv",
        "(export name-of)\n\n(deftrait shows (rust \"std::fmt::Display\") i64)\n\n(defn name-of (n) (match n (1 \"one\") (_ \"many\")))\n",
    );
    let stderr = sandbox
        .compiler(&["lint", "tests"])
        .assert_exit_code(0)
        .stderr();
    assert_eq!(stderr.matches("warning[L0217]").count(), 1, "{stderr}");
}

#[test]
fn lint_prints_a_lint_of_a_module_that_a_task_loads_once() {
    let sandbox = LintedProject::with_an_unreachable_arm("path_whole", "");
    for arguments in [&["lint"][..], &["lint", "src"]] {
        let stderr = sandbox.compiler(arguments).assert_exit_code(1).stderr();
        assert_eq!(stderr.matches("warning[L0803]").count(), 1, "{stderr}");
        assert!(stderr.contains("--> src/shapes.knv:"), "{stderr}");
    }
}

#[test]
fn lint_prints_a_lint_of_a_module_that_only_a_task_loads() {
    let sandbox = LintedProject::with_an_unreachable_arm("path_only_task", "")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .without_file("tests/naming.knv");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert_eq!(stderr.matches("warning[L0803]").count(), 1, "{stderr}");
}

#[test]
fn lint_of_a_path_fails_on_a_task_error_and_prints_no_lint_from_outside_the_path() {
    let sandbox = LintedProject::with_a_failing_task("path_task_error", DENIED);
    let stderr = sandbox
        .compiler(&["lint", "tests"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.contains("error[L0401]"), "{stderr}");
    assert!(!stderr.contains("L0803"), "{stderr}");
}

#[test]
fn lint_prints_the_lints_of_a_failing_program_beside_its_errors_under_the_path_alone() {
    let sandbox = LintedProject::with_an_unreachable_arm("path_failing", "")
        .with_file("src/main.knv", &format!("(use shapes)\n\n{MISTYPED_SUM}"))
        .without_directory("tests")
        .without_directory("tasks");
    for (path, lints) in [("src/main.knv", 0), ("src", 1)] {
        let stderr = sandbox
            .compiler(&["lint", path])
            .assert_exit_code(1)
            .stderr();
        assert!(stderr.contains("error[L0401]"), "{stderr}");
        assert_eq!(stderr.matches("warning[L0803]").count(), lints, "{stderr}");
    }
}

#[test]
fn lint_of_a_path_prints_a_warning_that_is_no_lint_of_a_failing_program_outside_the_path() {
    let sandbox = LintedProject::with_an_unreachable_arm("path_failing_warning", "").with_file(
        "src/main.knv",
        &format!("(deftrait shows (rust \"std::fmt::Display\") i64)\n\n{MISTYPED_SUM}"),
    );
    let stderr = sandbox
        .compiler(&["lint", "tests"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.contains("error[L0401]"), "{stderr}");
    assert!(stderr.contains("warning[L0217]"), "{stderr}");
}

#[test]
fn lint_prints_the_lints_of_a_module_that_only_a_failing_task_loads_under_the_path_alone() {
    let sandbox = LintedProject::with_a_failing_task("path_failing_task", "")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .without_directory("tests");
    for (arguments, lints) in [
        (&["lint"][..], 1),
        (&["lint", "src"], 1),
        (&["lint", "src/main.knv"], 0),
    ] {
        let stderr = sandbox.compiler(arguments).assert_exit_code(1).stderr();
        assert_eq!(stderr.matches("error[L0401]").count(), 1, "{stderr}");
        assert_eq!(stderr.matches("warning[L0803]").count(), lints, "{stderr}");
    }
}

#[test]
fn lint_prints_a_lint_once_of_a_module_that_a_failing_task_and_another_program_load() {
    let stderr = LintedProject::with_a_failing_task("path_failing_task_shared", "")
        .compiler(&["lint"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(stderr.matches("error[L0401]").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("warning[L0803]").count(), 1, "{stderr}");
}
