use knave::language::Language;

use crate::support::projects::{
    HELPER_TASK, HELPER_TASK_TEST, PROJECT_TESTS, ROOT_ENTRY, ROOT_ENTRY_PROJECT,
};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn test_in_a_project_reaches_a_source_module() {
    let sandbox = Sandbox::admitted("project_test_source").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", "tests", "--exact", "parse/parses"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest parse/parses ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_file_in_a_project_reaches_a_source_module() {
    let sandbox = Sandbox::admitted("project_test_file").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", "tests/parse.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test parse/parses ... ok\n\
         test parser/parses-itself ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_of_the_project_root_loads_each_source_module_once() {
    let sandbox = Sandbox::admitted("project_test_root").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", ".", "--filter", "pars"]);
    assert_snapshot!(test.assert_silent_success().stdout());
}

#[test]
fn test_in_a_project_reaches_a_library() {
    let sandbox = Sandbox::admitted("project_test_library").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", "tests", "--exact", "shout/shouts"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest shout/shouts ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_directory_module_shadows_a_source_module() {
    let sandbox = Sandbox::admitted("project_test_shadowing").with_fixture_tree("libraries");
    let test = sandbox.compiler_in(
        "tested-app",
        &[
            "test",
            "shadowing-tests",
            "--exact",
            "greets/reads-the-test-greeting",
        ],
    );
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest greets/reads-the-test-greeting ... ok\n1 passed, 0 failed\n"
    );
    assert_snapshot!(test.stderr());
}

#[test]
fn test_in_a_project_warns_of_a_source_module_hidden_by_a_library() {
    let sandbox = Sandbox::admitted("project_test_hidden_source")
        .with_fixture_tree("libraries")
        .with_file("tested-app/src/hints.knv", "(def unused 1)\n");
    let test = sandbox.compiler_in("tested-app", &["test", "tests", "--exact", "shout/shouts"]);
    assert_snapshot!(test.assert_exit_code(0).stderr());
}

#[test]
fn test_refuses_a_test_file_that_takes_a_compiler_module_path() {
    let failing_test = "(use prelude/test deftest assert)\n(deftest fails (assert false))\n";
    let sandbox = Sandbox::admitted("test_compiler_module_paths")
        .with_file("tests/prelude.knv", failing_test)
        .with_file("tests/kernel.knv", failing_test)
        .with_file("tests/code.knv", "this does not ) read (\n")
        .with_file("tests/prelude/vec.knv", failing_test)
        .with_file("tests/prelude/extra.knv", failing_test)
        .with_file("tests/other.knv", failing_test);
    let test = sandbox.compiler(&["test", "tests"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_of_one_file_refuses_a_file_that_takes_a_compiler_module_path() {
    let failing_test = "(use prelude/test deftest assert)\n(deftest fails (assert false))\n";
    let sandbox = Sandbox::admitted("test_one_compiler_module_path")
        .with_file("tests/kernel.knv", failing_test);
    let test = sandbox.compiler(&["test", "tests/kernel.knv"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_refuses_a_test_file_that_takes_a_library_module_path() {
    let failing_test = "(use prelude/test deftest assert)\n(deftest fails (assert false))\n";
    let sandbox = Sandbox::admitted("test_library_module_paths")
        .with_fixture_tree("libraries")
        .with_file("tested-app/tests/hints.knv", failing_test)
        .with_file("tested-app/tests/hints/extra.knv", failing_test);
    let test = sandbox.compiler_in("tested-app", &["test"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_refuses_a_source_file_that_takes_a_library_module_path() {
    let sandbox = Sandbox::admitted("test_source_library_module_path")
        .with_fixture_tree("libraries")
        .with_file("tested-app/src/hints.knv", "(def unused 1)\n");
    let test = sandbox.compiler_in("tested-app", &["test", "src"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_outside_a_project_resolves_use_from_the_directory_alone() {
    let sandbox = Sandbox::admitted("loose_test").with_fixture_tree("loose-tests");
    let test = sandbox.compiler(&["test", "tests"]);
    assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_without_a_path_runs_the_project_tests_directory_from_a_subdirectory() {
    let sandbox = Sandbox::admitted("project_test_default").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app/src", &["test"]);
    assert_snapshot!(test.assert_silent_success().stdout());
}

#[test]
fn test_without_a_path_in_a_project_without_tests_directory_runs_no_tests() {
    let sandbox = Sandbox::admitted("project_test_no_tests").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("app", &["test"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 0 tests\n0 passed, 0 failed\n"
    );
}

#[test]
fn test_without_a_path_in_a_project_whose_tests_is_a_file_runs_no_tests() {
    let sandbox = Sandbox::admitted("project_test_tests_file")
        .with_fixture_tree("libraries")
        .with_file("app/tests", "");
    let test = sandbox.compiler_in("app", &["test"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 0 tests\n0 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_named_missing_tests_directory_in_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("project_test_named_no_tests").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("app", &["test", "tests"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `tests`"),
        "{}",
        test.stderr()
    );
}

#[test]
fn test_without_a_path_outside_a_project_is_a_usage_error() {
    let test = Sandbox::admitted("test_without_path").compiler(&["test"]);
    assert_snapshot!(test.assert_exit_code(2).stderr());
}

#[test]
fn test_refuses_a_test_file_that_cannot_be_a_module() {
    let sandbox = Sandbox::admitted("test_unnamable_file")
        .with_file(&Language::project_file_name(), "(defproject unnamable)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("tests/bad name.knv", "(deftest t (assert true))\n");
    let test = sandbox.compiler(&["test"]).assert_exit_code(2).stderr();
    assert!(
        test.contains("error: `tests/bad name.knv` cannot be a module"),
        "{test}"
    );
    assert!(!test.contains("<tests>"), "{test}");
}

#[test]
fn test_can_use_a_task_module_beside_a_root_entry() {
    let sandbox = Sandbox::admitted("test_task_helper")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY)
        .with_file("tasks/build.knv", HELPER_TASK)
        .with_file("tests/build_test.knv", HELPER_TASK_TEST);
    let test = sandbox.compiler(&["test"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest tests/build_test/louder ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_of_the_project_with_a_library_inside_the_source_root_loads_it_once() {
    let sandbox = Sandbox::admitted("test_project_vendored_library")
        .with_file(
            &Language::project_file_name(),
            "(defproject tiles\n  (libraries (shapes :path \"src/vendor/shapes\")))\n",
        )
        .with_file(
            "src/main.knv",
            "(use shapes area)\n\n(defn main () (prn (area 2)))\n",
        )
        .with_file("src/vendor/shapes/project.knv", "(defproject shapes)\n")
        .with_file(
            "src/vendor/shapes/src/lib.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        )
        .with_file("tests/a_test.knv", PROJECT_TESTS);
    sandbox.compiler(&["test", "."]).assert_exit_code(0);
}

struct VendoredLibraryProject {
    sandbox: Sandbox,
}

impl VendoredLibraryProject {
    const EVERY_TEST_RUN: &str = "running 2 tests\ntest tests/a_test/adds ... ok\ntest vendor/shapes/src/lib/adds ... ok\n2 passed, 0 failed\n";

    fn new(name: &str, user: &str) -> Self {
        let sandbox = Sandbox::admitted(name)
            .with_file(
                &Language::project_file_name(),
                "(defproject tiles\n  (libraries (shapes :path \"src/vendor/shapes\")))\n",
            )
            .with_file(user, "(use shapes area)\n\n(export twice)\n\n(defn twice () (area 2))\n")
            .with_file("src/vendor/shapes/project.knv", "(defproject shapes)\n")
            .with_file(
                "src/vendor/shapes/src/lib.knv",
                "(use prelude/test assert deftest)\n\n(export area)\n\n(defn area (side) (* side side))\n\n(deftest adds (assert (= (area 2) 4)))\n",
            )
            .with_file("tests/a_test.knv", PROJECT_TESTS);
        Self { sandbox }
    }

    fn test_everything(&self) -> String {
        let test = self.sandbox.compiler(&["test", "."]);
        test.assert_silent_success().stdout().to_string()
    }
}

#[test]
fn test_of_the_project_runs_a_vendored_library_test_after_main_uses_it() {
    let test = VendoredLibraryProject::new("vendored_used_first", "src/main.knv").test_everything();
    assert_eq!(test, VendoredLibraryProject::EVERY_TEST_RUN);
}

#[test]
fn test_of_the_project_runs_a_vendored_library_test_before_a_module_uses_it() {
    let test = VendoredLibraryProject::new("vendored_used_last", "src/zz.knv").test_everything();
    assert_eq!(test, VendoredLibraryProject::EVERY_TEST_RUN);
}
