use crate::support::placed_tests_fixture::PlacedTestsFixture;
use crate::support::snapshots::assert_snapshot;

#[test]
fn test_keeps_silent_on_a_test_linked_under_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_linked", "warn");
    PlacedTestsFixture::link(&sandbox, "stock/tests/aliased.knv", "../shared/filed.knv");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    let stderr = test.stderr();
    assert!(
        stdout.contains("test aliased/restocks-through-a-file-link ... ok"),
        "{stdout}"
    );
    assert!(!stderr.contains("through-a-file-link"), "{stderr}");
}

#[test]
fn test_skips_a_folder_linked_out_of_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_folder_link", "warn");
    PlacedTestsFixture::link(&sandbox, "stock/tests/shelf", "../shelf");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    assert!(stdout.contains("test restocking/"), "{stdout}");
    assert!(!stdout.contains("through-a-folder-link"), "{stdout}");
}

#[test]
fn test_keeps_silent_on_a_test_used_through_a_folder_linked_under_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_used_through_link", "warn")
        .with_file("stock/tests/shelved.knv", "(use shelf/outside)\n");
    PlacedTestsFixture::link(&sandbox, "stock/tests/shelf", "../shelf");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    let stderr = test.stderr();
    assert!(
        stdout.contains("test shelf/outside/restocks-through-a-folder-link ... ok"),
        "{stdout}"
    );
    assert!(!stderr.contains("through-a-folder-link"), "{stderr}");
}

#[test]
fn test_keeps_silent_on_a_test_file_linked_into_the_tasks_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_linked_task", "warn");
    PlacedTestsFixture::link(&sandbox, "stock/tests/tasked.knv", "../tasks/restock.knv");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    let stderr = test.stderr();
    assert!(
        stdout.contains("test tasked/restocks-a-shelf ... ok"),
        "{stdout}"
    );
    assert!(!stderr.contains("tests/tasked.knv"), "{stderr}");
}

#[test]
fn test_warns_of_each_test_outside_the_tests_directory_and_runs_it() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_warn", "warn");
    let test = sandbox.compiler_in("stock", &["test"]);
    test.assert_exit_code(0);
    assert_snapshot!(format!("{}\n{}", test.stdout(), test.stderr()));
}

#[test]
fn test_fails_on_a_denied_test_outside_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_deny", "deny");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stderr = test.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0810]"), "{stderr}");
}
