use knave::language::Language;

use crate::lint::needless_type_project::NeedlessTypeProject;
use crate::support::programs::{
    AREA_OF_A_STRING, GREETING, MISSING_BANG, SECOND_TRAIT_PATH, UNREACHABLE_ARM, UNUSED_BINDING,
};
use crate::support::projects::DOCUMENTED_PROJECT;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;
use crate::support::whole_project::WholeProject;

const UNREACHABLE_ARM_AND_UNUSED_BINDING: &str = "(defn pick (x) (match x (_ 1) (_ 2)))\n\n(defn main ()\n  (let (unused 1)\n    (println (pick 2))))\n";
const LIBRARY_WITH_UNUSED_BINDING: &str =
    "(export helper)\n\n(defn helper ()\n  (let (unread 1)\n    2))\n";
const LIBRARY_CALL_WITH_UNUSED_BINDING: &str =
    "(use helping helper)\n\n(defn main ()\n  (let (own 1)\n    (println (helper))))\n";
const UNREACHABLE_DEFINITION: &str = "(defn helper (x) (* x 2))\n\n(defn main () (println 1))\n";
const UNUSED_IMPORT: &str =
    "(use format pad-left shout)\n\n(defn main () (println (pad-left \"a\")))\n";
const DEEP_NOTE: &str = "\
(use code add-module-note number-gt number-sub list)
(def bury (fn (form count)
  (if (number-gt count 0) (recur (list form) (number-sub count 1)) form)))
(def leave-note (macro (form)
  (do (add-module-note (quote stuff) (bury (quote x) 4094)) (quote (do)))))
(leave-note)
(defn main () (println 1))
";

#[test]
fn lint_prints_an_unread_binding_and_exits_one() {
    let sandbox = Sandbox::admitted("lint_warning").with_file("unused.knv", UNUSED_BINDING);
    let lint = sandbox.compiler(&["lint", "unused.knv"]);
    lint.assert_exit_code(1);
    assert_eq!(lint.stdout(), "");
    assert!(
        lint.stderr()
            .starts_with("error[L0801]: `unused` is never read\n --> unused.knv:2:9\n"),
        "{}",
        lint.stderr()
    );
}

#[test]
fn lint_shows_a_note_too_deep_for_a_rule_in_the_program() {
    let sandbox = Sandbox::admitted("lint_deep_note").with_file("deep.knv", DEEP_NOTE);
    let lint = sandbox.compiler(&["lint", "deep.knv"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0325]: "), "{stderr}");
    assert!(stderr.contains("--> deep.knv:"), "{stderr}");
}

#[test]
fn lint_of_a_project_shows_a_note_too_deep_for_a_rule_in_the_program() {
    let sandbox =
        NeedlessTypeProject::with_project_file("lint_project_deep_note", "(defproject demo)\n")
            .with_file("src/main.knv", DEEP_NOTE);
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0325]: "), "{stderr}");
    assert!(stderr.contains("--> src/main.knv:"), "{stderr}");
}

#[test]
fn lint_of_a_program_with_no_warning_exits_zero() {
    let sandbox = Sandbox::admitted("lint_clean").with_file("greeting.knv", GREETING);
    let lint = sandbox.compiler(&["lint", "greeting.knv"]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_of_a_program_whose_only_warning_is_no_lint_exits_zero() {
    let sandbox =
        Sandbox::admitted("lint_no_lint_warning").with_file("shows.knv", SECOND_TRAIT_PATH);
    let lint = sandbox.compiler(&["lint", "shows.knv"]);
    let stderr = lint.assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0217]: "), "{stderr}");
    assert!(!stderr.contains("[L08"), "{stderr}");
}

#[test]
fn lint_denying_warnings_passes_on_a_warning_that_is_no_lint() {
    let sandbox =
        Sandbox::admitted("lint_no_lint_denied").with_file("shows.knv", SECOND_TRAIT_PATH);
    let lint = sandbox.compiler(&["lint", "--deny-warnings", "shows.knv"]);
    let stderr = lint.assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0217]: "), "{stderr}");
}

#[test]
fn lint_exits_one_on_an_unreachable_definition() {
    let sandbox = Sandbox::admitted("lint_unreachable_definition")
        .with_file("helper.knv", UNREACHABLE_DEFINITION);
    let stderr = sandbox
        .compiler(&["lint", "helper.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.starts_with("error[L0807]: "), "{stderr}");
}

#[test]
fn lint_exits_one_on_an_unused_import() {
    let sandbox = Sandbox::admitted("lint_unused_import")
        .with_file(
            "format.knv",
            "(export pad-left shout)\n\n(defn pad-left (s) s)\n\n(defn shout (s) s)\n",
        )
        .with_file("main.knv", UNUSED_IMPORT);
    let stderr = sandbox
        .compiler(&["lint", "main.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.starts_with("error[L0808]: "), "{stderr}");
}

#[test]
fn lint_of_a_file_outside_a_project_prints_the_warnings_of_its_modules() {
    let sandbox = Sandbox::admitted("lint_module_of_lone_file")
        .with_file(
            "shapes.knv",
            "(export area)\n\n(defn area (w h) (let (unused 1) (* w h)))\n",
        )
        .with_file(
            "main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2 3)))\n",
        );
    let stderr = sandbox
        .compiler(&["lint", "main.knv"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(WholeProject::unused_in(&stderr), ["shapes.knv"]);
}

#[test]
fn lint_exits_one_on_a_failing_program_with_no_other_lint() {
    let sandbox = WholeProject::shared_module("lint_failing_without_lints")
        .with_file(
            "src/shapes.knv",
            "(export area)\n\n(defn area (w h) (* w h))\n",
        )
        .with_file(
            "examples/wip.knv",
            "(defn main () (println undefined-name))\n",
        );
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(lint.contains("error[L0201]"), "{lint}");
}

#[test]
fn lint_exits_one_on_an_unreachable_arm() {
    let sandbox = Sandbox::admitted("lint_unreachable_arm").with_file("pick.knv", UNREACHABLE_ARM);
    let stderr = sandbox
        .compiler(&["lint", "pick.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.contains("error[L0803]: "), "{stderr}");
}

#[test]
fn lint_exits_one_on_a_missing_bang() {
    let sandbox = Sandbox::admitted("lint_missing_bang").with_file("clamp.knv", MISSING_BANG);
    let stderr = sandbox
        .compiler(&["lint", "clamp.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.starts_with("error[L0804]: "), "{stderr}");
}

#[test]
fn lint_exits_as_check_does_on_a_program_with_an_error() {
    let sandbox = Sandbox::admitted("lint_error").with_file("area.knv", AREA_OF_A_STRING);
    let lint = sandbox.compiler(&["lint", "area.knv"]);
    let check = sandbox.compiler(&["check", "area.knv"]);
    assert_eq!(
        (lint.output.status.code(), lint.stderr()),
        (check.output.status.code(), check.stderr())
    );
    assert!(!lint.stderr().contains("L0801"));
}

#[test]
fn lint_keeps_its_rules_when_a_project_holds_a_prelude_directory() {
    let sandbox = Sandbox::admitted("lint_prelude_directory")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/main.knv", UNUSED_BINDING)
        .with_file("prelude/lint.knv", "(export rule-names check-rule)\n(def rule-names (quote ()))\n(def check-rule (fn (rule table) (do)))\n");
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(1);
    assert!(lint.stderr().contains("error[L0801]"), "{}", lint.stderr());
}

#[test]
fn lint_prints_the_check_warnings_and_the_lint_warnings_apart() {
    let sandbox = Sandbox::admitted("lint_check_warnings")
        .with_file("pick.knv", UNREACHABLE_ARM_AND_UNUSED_BINDING);
    let lint = sandbox.compiler(&["lint", "pick.knv"]);
    assert_snapshot!(lint.transcript());
}

#[test]
fn lint_reports_no_binding_of_a_library() {
    let sandbox = Sandbox::admitted("lint_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (helping :path \"../helping\")))\n",
        )
        .with_file("app/src/main.knv", LIBRARY_CALL_WITH_UNUSED_BINDING)
        .with_file(
            &format!("helping/{}", Language::project_file_name()),
            "(defproject helping)\n",
        )
        .with_file("helping/src/lib.knv", LIBRARY_WITH_UNUSED_BINDING);
    let lint = sandbox.compiler_in("app", &["lint"]);
    lint.assert_exit_code(1);
    assert_eq!(
        lint.stderr().matches("error[L0801]").count(),
        1,
        "{}",
        lint.stderr()
    );
    assert!(
        lint.stderr().contains("`own` is never read"),
        "{}",
        lint.stderr()
    );
}
