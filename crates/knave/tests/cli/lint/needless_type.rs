use knave::language::Language;

use crate::lint::needless_type_project::NeedlessTypeProject;
use crate::support::sandbox::Sandbox;
use crate::support::whole_project::WholeProject;

#[test]
fn lint_exits_one_on_a_denied_needless_type_that_check_does_not_print() {
    let sandbox = NeedlessTypeProject::at_level("lint_needless_type_deny", "deny");
    let lint_stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(lint_stderr.starts_with("error[L0809]: "), "{lint_stderr}");
    let check = sandbox.compiler(&["check"]);
    check.assert_exit_code(0);
    assert_eq!(check.stderr(), "");
}

#[test]
fn lint_prints_a_warned_needless_type_and_exits_zero() {
    let sandbox = NeedlessTypeProject::at_level("lint_needless_type_warn", "warn");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0809]: "), "{stderr}");
}

#[test]
fn lint_leaves_needless_type_off_unless_the_project_turns_it_on() {
    let sandbox =
        NeedlessTypeProject::with_project_file("lint_needless_type_off", "(defproject demo)\n");
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_denying_warnings_leaves_needless_type_off_unless_the_project_turns_it_on() {
    let sandbox = NeedlessTypeProject::with_project_file(
        "lint_needless_type_off_denying_warnings",
        "(defproject demo)\n",
    );
    let lint = sandbox.compiler(&["lint", "--deny-warnings"]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_denying_warnings_fails_on_a_warned_needless_type() {
    let sandbox = NeedlessTypeProject::at_level("lint_needless_type_deny_warnings", "warn");
    let lint = sandbox.compiler(&["lint", "--deny-warnings"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.starts_with("error[L0809]: "), "{stderr}");
}

#[test]
fn lint_tries_an_exported_type_in_its_own_module() {
    let sandbox = NeedlessTypeProject::at_level("lint_exported_needless_type", "deny")
        .with_file(
            "src/geometry.knv",
            "(export area double)\n\n(type area (fn (int int) int))\n\n(defn area (w h) (* w h))\n\n(type double (fn (int) int))\n\n(defn double (x) (* 2 x))\n",
        )
        .with_file(
            "src/main.knv",
            "(use geometry area double)\n\n(defn main () (println (double (area 2 3))))\n",
        );
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(stderr.contains("`double` does not need"), "{stderr}");
    assert!(!stderr.contains("`area`"), "{stderr}");
}

#[test]
fn lint_keeps_a_declaration_that_a_test_program_needs() {
    let sandbox = WholeProject::lint_gaps("lint_gaps");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(!lint.contains("`describe`"), "{lint}");
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["tasks/hello.knv", "tests/moves-test.knv"]
    );
}

#[test]
fn lint_warns_a_test_program_caller_of_a_declaration_the_entry_refuses() {
    let sandbox = NeedlessTypeProject::refused_by_the_entry("lint_refused_by_the_entry");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(0).stderr();
    assert!(stderr.contains("`triple` does not need"), "{stderr}");
    assert!(!stderr.contains("`scale`"), "{stderr}");
}

#[test]
fn lint_of_a_named_file_keeps_a_declaration_another_program_needs() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_named_files").with_file(
        "tests/plain-test.knv",
        "(use moves ->applied)\n\n(deftest plain\n  (assert (= (:after (->applied :move (str \"a\") :after (str \"b\"))) \"b\")))\n",
    );
    for file in ["tests/plain-test.knv", "src/main.knv", "src/moves.knv"] {
        let lint = sandbox.compiler(&["lint", file]);
        lint.assert_exit_code(0);
        assert_eq!(lint.stderr(), "", "{file}");
    }
}

#[test]
fn lint_runs_no_needless_type_trial_beside_a_failing_program() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_failing_test").with_file(
        "tests/extra-test.knv",
        "(deftest t (assert (= (nope) 1)))\n",
    );
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(lint.contains("error[L0201]"), "{lint}");
    assert!(!lint.contains("L0809"), "{lint}");
}

#[test]
fn lint_keys_a_declaration_by_its_file_in_every_program() {
    let sandbox = Sandbox::admitted("lint_one_key_per_file")
        .with_file(
            &Language::project_file_name(),
            "(defproject twofalse (lints (needless-type deny)))\n",
        )
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file(
            "examples/a/b.knv",
            "(export ->applied applied describe)\n\n(defstruct applied :move string :after string)\n\n(type describe (fn ((ref applied)) string))\n\n(defn describe (applied) (str (:move applied) \" then \" (:after applied)))\n",
        )
        .with_file(
            "examples/z.knv",
            "(use a/b ->applied)\n\n(export attempt)\n\n(defstruct attempt :move string :after string)\n\n(defn main ()\n  (println (:move (->applied :move (str \"a\") :after (str \"b\")))))\n",
        );
    let lint = sandbox.compiler(&["lint"]).stderr();
    assert!(!lint.contains("L0809"), "{lint}");
}

#[test]
fn lint_skipping_the_body_probe_gives_the_same_warnings() {
    let sandbox = NeedlessTypeProject::at_level("lint_skip_body_probe", "warn");
    let probed = sandbox.compiler(&["lint"]).assert_exit_code(0).stderr();
    let skipped = sandbox.compiler(&["lint", "--skip-body-probe"]);
    assert!(probed.contains("L0809"), "{probed}");
    assert_eq!(skipped.assert_exit_code(0).stderr(), probed);
}

#[test]
fn lint_help_hides_the_flag_that_skips_the_body_probe() {
    let help = Sandbox::admitted("lint_help_hidden").compiler(&["lint", "--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("probe"));
}
