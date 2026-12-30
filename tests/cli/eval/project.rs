use super::SESSION;
use crate::support::projects::PROJECT;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const SHAPES: &str = "(export circle)\n(defn circle (r) (* 3 r r))\n";
const SHAPES_USER: &str = "(use shapes circle)\n";
const SELF_IMPORT: &str = "(use sub/c)\n\n(defn f () 1)\n";

#[test]
fn eval_reads_the_module_from_standard_input() {
    let sandbox = Sandbox::admitted("eval_stdin");
    let eval = sandbox.compiler_reading(SESSION, &["eval", "--stdin", "unsaved.knv", "(square 7)"]);
    assert_eq!(eval.assert_silent_success().stdout(), "49\n");
}

#[test]
fn eval_resolves_use_from_the_root() {
    let sandbox = Sandbox::admitted("eval_root")
        .with_file("shapes.knv", SHAPES)
        .with_file("src/user.knv", SHAPES_USER);
    let eval = sandbox.compiler(&["eval", "--root", ".", "src/user.knv", "(circle 2)"]);
    assert_eq!(eval.assert_silent_success().stdout(), "12\n");
}

#[test]
fn eval_names_a_module_in_a_directory_that_does_not_exist() {
    let sandbox = Sandbox::admitted("project_absent_directory");
    let eval = sandbox.compiler_reading(
        "(defn f () 1)\n",
        &["eval", "--stdin", "notes/draft.knv", "(f)"],
    );
    assert_eq!(eval.assert_silent_success().stdout(), "1\n");
}

#[test]
fn eval_with_a_root_names_a_module_by_its_path_from_the_root() {
    let sandbox = Sandbox::admitted("root_module_name").with_file("sub/c.knv", SELF_IMPORT);
    let eval = sandbox.compiler(&["eval", "--root", ".", "sub/c.knv", "(f)"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_resolves_use_from_the_project_source_root() {
    let sandbox = Sandbox::admitted("project_eval").with_project(PROJECT);
    let eval = sandbox.compiler_in("src/text", &["eval", "shout.knv", "(shout \"a\")"]);
    assert_eq!(eval.assert_silent_success().stdout(), "\"a!\"\n");
}

#[test]
fn eval_with_a_root_reaches_the_project_libraries() {
    let sandbox = Sandbox::admitted("library_eval_root").with_fixture_tree("libraries");
    let eval = sandbox.compiler_in(
        "app",
        &["eval", "--root", "src", "src/main.knv", "(shout \"e\")"],
    );
    assert_eq!(eval.assert_silent_success().stdout(), "\"e!k\"\n");
}

#[test]
fn eval_in_a_project_with_crates_says_it_cannot_use_them_yet() {
    let eval = Sandbox::compiler_in_fixture("crates/app", &["eval", "src/main.knv", "1"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_names_the_library_that_adds_crates() {
    let eval =
        Sandbox::compiler_in_fixture("crates/library-eval-app", &["eval", "src/main.knv", "1"]);
    assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_with_a_root_in_a_project_with_crates_says_it_cannot_use_them_yet() {
    let eval = Sandbox::compiler_in_fixture(
        "crates/app",
        &["eval", "--root", "src", "src/main.knv", "1"],
    );
    assert!(
        eval.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0719]: `eval` cannot use crate dependencies yet")
    );
}
