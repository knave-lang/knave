use std::fs;

use knave::language::Language;

use super::{LOOP_CALL, LOOP_CALL_SHAPED};
use crate::support::programs::{LOOP_SHAPE, LOOPING_LIBRARY_ROOT};
use crate::support::projects::PROJECT;
use crate::support::sandbox::Sandbox;

const HEADLESS_LOOP_SHAPE: &str = "(use prelude/macros header-shape)\n\n(export dotimes)\n\n(defrule dotimes ((binding body ...) (do body ...)))\n\n(header-shape (dotimes))\n";
const LOOPING_CALL: &str = "(use looping dotimes)\n\n(dotimes (index 10) (println \"first line of the body\") (println index))\n";
const LOOPING_CALL_SHAPED: &str = "(use looping dotimes)\n\n(dotimes (index 10)\n  (println \"first line of the body\")\n  (println index))\n";

#[test]
fn fmt_of_standard_input_reads_shapes_from_modules_beside_its_stdin_path() {
    let sandbox =
        Sandbox::admitted("fmt_standard_input_shapes").with_file("shapes/loops.knv", LOOP_SHAPE);
    let formatted = sandbox.compiler_reading(
        LOOP_CALL,
        &["fmt", "--stdin-path", "programs/main.knv", "-"],
    );
    formatted.assert_silent_success();
    assert_eq!(formatted.stdout(), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_test_file_by_a_shape_in_the_project_source() {
    let sandbox = Sandbox::admitted("fmt_test_file_shapes")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("tests/loops-test.knv", LOOP_CALL);
    sandbox
        .compiler(&["fmt", "tests/loops-test.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("tests/loops-test.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_task_file_by_a_shape_in_the_project_source() {
    let sandbox = Sandbox::admitted("fmt_task_file_shapes")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("tasks/demo/loops.knv", LOOP_CALL);
    sandbox
        .compiler(&["fmt", "tasks/demo/loops.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("tasks/demo/loops.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_call_by_a_shape_in_a_library_of_the_project() {
    let sandbox = Sandbox::admitted("fmt_library_shapes")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (looping :path \"../looping\")))\n",
        )
        .with_file("app/src/main.knv", LOOPING_CALL)
        .with_file(
            &format!("looping/{}", Language::project_file_name()),
            "(defproject looping)\n",
        )
        .with_file("looping/src/lib.knv", LOOPING_LIBRARY_ROOT)
        .with_file("looping/src/shapes/loops.knv", LOOP_SHAPE);
    sandbox
        .compiler(&["fmt", "app/src/main.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("app/src/main.knv"), LOOPING_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_call_by_a_shape_in_a_fetched_git_library() {
    let sandbox = Sandbox::admitted("fmt_git_library_shapes")
        .with_looping_git_library()
        .with_file("git-app/src/main.knv", LOOPING_CALL);
    sandbox
        .compiler_in("git-app", &["fmt", "src/main.knv"])
        .assert_silent_success();
    assert_eq!(
        sandbox.contents("git-app/src/main.knv"),
        LOOPING_CALL_SHAPED
    );
}

#[test]
fn fmt_check_lays_out_alike_by_a_git_library_with_an_empty_and_a_filled_git_store() {
    let sandbox = Sandbox::admitted("fmt_check_git_store")
        .with_looping_git_library()
        .with_file("git-app/src/main.knv", LOOPING_CALL_SHAPED);
    let store = sandbox.git_store();
    assert!(!store.exists());
    sandbox
        .compiler_in("git-app", &["fmt", "--check", "src/main.knv"])
        .assert_silent_success();
    assert_eq!(
        fs::read_dir(&store).expect("fmt fills the store").count(),
        1
    );
    sandbox
        .compiler_in("git-app", &["fmt", "--check", "src/main.knv"])
        .assert_silent_success();
}

#[test]
fn fmt_lays_out_by_a_library_that_hides_a_local_module() {
    let sandbox = Sandbox::admitted("fmt_library_hides_local")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (looping :path \"../looping\")))\n",
        )
        .with_file("app/src/main.knv", LOOPING_CALL)
        .with_file("app/src/looping.knv", HEADLESS_LOOP_SHAPE)
        .with_file(
            &format!("looping/{}", Language::project_file_name()),
            "(defproject looping)\n",
        )
        .with_file("looping/src/lib.knv", LOOPING_LIBRARY_ROOT)
        .with_file("looping/src/shapes/loops.knv", LOOP_SHAPE);
    sandbox
        .compiler(&["fmt", "app/src/main.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("app/src/main.knv"), LOOPING_CALL_SHAPED);
}
