use knave::language::Language;

use crate::support::programs::UNCLOSED;
use crate::support::projects::{PROJECT, PROJECT_TESTS};
use crate::support::sandbox::Sandbox;

#[test]
fn test_runs_the_tests_of_every_module_of_a_directory() {
    let sandbox = Sandbox::admitted("test_directory")
        .with_file("checks/text.knv", "(use prelude/test assert deftest)\n(use shelf/stock restock)\n\n(deftest restocks (assert (= (restock 1) 2)))\n")
        .with_file("checks/notes.txt", "(deftest ignored (assert false))\n")
        .with_file("checks/shelf/stock.knv", "(use prelude/test assert deftest)\n\n(export restock)\n\n(defn restock (count) (+ count 1))\n\n(deftest keeps-count (assert (= (restock 0) 1)))\n");
    let test = sandbox.compiler(&["test", "checks"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test shelf/stock/keeps-count ... ok\n\
         test text/restocks ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_skips_hidden_directories_and_the_target_directory_of_its_walk() {
    let sandbox = Sandbox::admitted("test_skipped_directories")
        .with_file("checks/stock.knv", PROJECT_TESTS)
        .with_file("checks/.direnv/stock.knv", UNCLOSED)
        .with_file("checks/target/stock.knv", UNCLOSED)
        .with_file("checks/shelf/target/stock.knv", PROJECT_TESTS);
    let test = sandbox.compiler(&["test", "checks"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test shelf/target/stock/adds ... ok\n\
         test stock/adds ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_in_a_project_walks_a_target_directory_of_its_test_directory() {
    let sandbox = Sandbox::admitted("project_test_inner_target")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("tests/target/stock.knv", PROJECT_TESTS);
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest target/stock/adds ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_in_a_project_skips_only_the_project_build_directory() {
    let sandbox = Sandbox::admitted("project_test_skipped_directories")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("tests/stock.knv", PROJECT_TESTS)
        .with_file("tests/target/stock.knv", PROJECT_TESTS)
        .with_file("target/stock.knv", UNCLOSED)
        .with_file(".direnv/stock.knv", UNCLOSED);
    let test = sandbox.compiler(&["test", "."]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test tests/stock/adds ... ok\n\
         test tests/target/stock/adds ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_skips_the_project_file_in_a_directory() {
    let sandbox = Sandbox::admitted("project_test")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/checks.knv", PROJECT_TESTS);
    let test = sandbox.compiler(&["test", "."]);
    assert!(test.assert_exit_code(0).stdout().contains("1 passed"));
}

#[test]
fn test_of_a_folder_with_a_linked_folder_inside_runs_each_test_once() {
    let sandbox = Sandbox::admitted("test_linked_folder_once")
        .with_file("tests/sub/a_test.knv", PROJECT_TESTS);
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tests/alias"))
        .expect("the sandbox can hold a symbolic link");
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest alias/a_test/adds ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_folder_skips_a_link_out_of_it() {
    let sandbox = Sandbox::admitted("test_link_out_of_folder")
        .with_file("tests/a_test.knv", PROJECT_TESTS)
        .with_file("extra/b_test.knv", PROJECT_TESTS);
    std::os::unix::fs::symlink("../extra", sandbox.directory.join("tests/ext"))
        .expect("the sandbox can hold a symbolic link");
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest a_test/adds ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_in_a_hidden_folder_reached_through_a_link_runs() {
    let sandbox = Sandbox::admitted("test_link_to_hidden_folder")
        .with_file("tests/a_test.knv", PROJECT_TESTS)
        .with_file("tests/.shared/b_test.knv", PROJECT_TESTS);
    std::os::unix::fs::symlink(".shared", sandbox.directory.join("tests/shared"))
        .expect("the sandbox can hold a symbolic link");
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\ntest a_test/adds ... ok\ntest shared/b_test/adds ... ok\n2 passed, 0 failed\n"
    );
}
