use crate::support::programs::{GREETING, MISSING_BANG, UNBOUND_NAME, UNREACHABLE_ARM};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const MARKED_PROGRAM: &str = "\u{feff}(defn main () (println 1))\n";
const USES_PRELUDE_DIRECTORY: &str =
    "(use prelude/extra good)\n\n(defn main ()\n  (println (good)))\n";
const BROKEN_PRELUDE_DIRECTORY_MODULE: &str =
    "(export good)\n\n(def good (rust \"1\" (fn () i64)))\n\n(def broken (fn () (if 1 2 3)))\n";
const MANY_UNBOUND_NAMES: usize = 25;

#[test]
fn unreadable_file_is_a_usage_error() {
    let sandbox = Sandbox::admitted("unreadable_file");
    let check = sandbox.compiler(&["check", "missing.knv"]);
    assert!(
        check
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn check_prints_the_warnings_of_a_valid_program() {
    let sandbox = Sandbox::admitted("check_warns").with_file("pick.knv", UNREACHABLE_ARM);
    let check = sandbox.compiler(&["check", "pick.knv"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0803]: "), "{stderr}");
}

#[test]
fn check_is_silent_on_a_valid_program() {
    let sandbox = Sandbox::admitted("check_valid").with_file("greeting.knv", GREETING);
    let check = sandbox.compiler(&["check", "greeting.knv"]);
    check.assert_exit_code(0);
    assert_eq!(
        (check.stdout(), check.stderr()),
        (String::new(), String::new())
    );
}

#[test]
fn check_exits_zero_on_a_missing_bang() {
    let sandbox = Sandbox::admitted("check_missing_bang").with_file("clamp.knv", MISSING_BANG);
    let stderr = sandbox
        .compiler(&["check", "clamp.knv"])
        .assert_exit_code(0)
        .stderr();
    assert!(stderr.starts_with("warning[L0804]: "), "{stderr}");
}

#[test]
fn check_ignores_a_byte_order_mark() {
    let sandbox =
        Sandbox::admitted("check_byte_order_mark").with_file("marked.knv", MARKED_PROGRAM);
    sandbox
        .compiler(&["check", "marked.knv"])
        .assert_exit_code(0);
}

#[test]
fn check_keeps_its_exit_code_when_its_error_reader_closes() {
    let sandbox =
        Sandbox::admitted("check_closed_error_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["check", "unbound.knv"];
    sandbox.assert_exit_code_with_a_closed_error_pipe(&arguments, 1);
}

#[test]
fn check_reports_an_unused_broken_definition_in_a_user_prelude_directory() {
    let sandbox = Sandbox::admitted("user_prelude_directory")
        .with_file("prog.knv", USES_PRELUDE_DIRECTORY)
        .with_file("prelude/extra.knv", BROKEN_PRELUDE_DIRECTORY_MODULE);
    let check = sandbox.compiler(&["check", "prog.knv"]);
    check.assert_exit_code(1);
    assert!(check.stderr().contains("L0401"), "{}", check.stderr());
}

#[test]
fn check_reports_errors_without_terminal_styling() {
    let sandbox = Sandbox::admitted("check_errors").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler(&["check", "unbound.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_prints_every_diagnostic() {
    let sandbox = Sandbox::admitted("check_every_diagnostic")
        .with_unbound_names("flood.knv", MANY_UNBOUND_NAMES);
    let check = sandbox.compiler(&["check", "flood.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_leaves_a_docstring_example_unexpanded() {
    let sandbox = Sandbox::admitted("check_doc_example").with_file(
        "twice.knv",
        "(defn twice (x)\n  \"Doubles.\n\n  (twic 3)\n  => 6\"\n  (* 2 x))\n",
    );
    sandbox
        .compiler(&["check", "twice.knv"])
        .assert_exit_code(0);
}

#[test]
fn library_examples_take_steps_in_proportion_to_the_modules_of_the_project() {
    const MODULES: usize = 200;
    const STEPS_PER_MODULE: usize = 100;
    let sandbox = Sandbox::admitted("library_examples_steps")
        .with_library_example_check_over_modules(MODULES, MODULES * STEPS_PER_MODULE);
    sandbox.compiler(&["check", "main.knv"]).assert_exit_code(0);
}
