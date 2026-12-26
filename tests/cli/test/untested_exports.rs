use std::process::Command;

use crate::support::outcome::Outcome;
use crate::support::programs::PADDING_TESTS;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn test_lists_the_exports_that_no_test_writes() {
    let sandbox = Sandbox::admitted("test_untested")
        .with_file("app.knv", "(use prelude/test assert deftest)\n(use shelf restock)\n\n(deftest restocks (assert (= (restock 1) 2)))\n")
        .with_file("shelf.knv", "(export restock shelve stack)\n\n(defn restock (count) (+ count 1))\n\n(defn shelve (count) (- count 1))\n\n(defn stack (count) (* count 2))\n");
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (2 of 3): shelve stack\n\
         running 1 test\n\
         test app/restocks ... ok\n\
         1 passed, 0 failed\n"
    );
}

#[test]
fn test_rejects_untested_for_a_module_the_program_does_not_load() {
    let sandbox =
        Sandbox::admitted("test_untested_unloaded").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--untested", "shelf"]);
    test.assert_exit_code(2);
    assert_eq!(test.stdout(), "");
    assert_eq!(
        test.stderr(),
        "error: the program does not load module `shelf`\n"
    );
}

#[test]
fn test_runs_the_prelude_tests_and_lists_the_untested_prelude_names() {
    let mut command = Command::new(Sandbox::COMPILER);
    command
        .args(["test", "prelude/tests", "--untested", "prelude"])
        .current_dir(env!("CARGO_MANIFEST_DIR"));
    Sandbox::isolated(&mut command, &Sandbox::unsandboxed_cache());
    let test = Outcome::of(&mut command);
    assert_snapshot!(test.assert_silent_success().stdout());
}

#[test]
fn test_prints_no_names_when_a_test_writes_every_export() {
    let sandbox = Sandbox::admitted("test_all_written")
        .with_file(
            "app.knv",
            "(use prelude/test assert deftest)\n(use shelf restock)\n\n(deftest restocks (assert (= (restock 1) 2)))\n",
        )
        .with_file(
            "shelf.knv",
            "(export restock)\n\n(defn restock (count) (+ count 1))\n",
        );
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (0 of 1)\nrunning 1 test\ntest app/restocks ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_does_not_count_a_binding_of_the_same_name_as_an_export() {
    let sandbox = Sandbox::admitted("test_same_name")
        .with_file(
            "app.knv",
            "(use prelude/test assert deftest)\n(use shelf shelve)\n\n(defn restock () (shelve 2))\n\n(deftest restocks (assert (= (restock) 1)))\n",
        )
        .with_file(
            "shelf.knv",
            "(export restock shelve)\n\n(defn restock (count) (+ count 1))\n\n(defn shelve (count) (- count 1))\n",
        );
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (2 of 2): restock shelve\nrunning 1 test\ntest app/restocks ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_lists_the_untested_names_of_a_program_with_no_tests() {
    let sandbox = Sandbox::admitted("test_untested_no_tests")
        .with_file(
            "app.knv",
            "(use shelf restock)\n\n(defn main () (println (restock 1)))\n",
        )
        .with_file(
            "shelf.knv",
            "(export restock)\n\n(defn restock (count) (+ count 1))\n",
        );
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (1 of 1): restock\nrunning 0 tests\n0 passed, 0 failed\n"
    );
}
