use crate::support::placed_tests_fixture::PlacedTestsFixture;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn check_keeps_silent_on_a_test_in_a_library_under_the_tasks_directory() {
    let sandbox = Sandbox::admitted("placed_tests_task_library").with_fixture_tree("placed-tests");
    let check = sandbox.compiler_in("stock", &["check"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(stderr.contains("restocks-a-shelf"), "{stderr}");
    assert!(!stderr.contains("counts-crates"), "{stderr}");
}

#[test]
fn check_warns_of_a_source_link_into_the_tests_directory() {
    let sandbox = Sandbox::admitted("placed_tests_source_link").with_fixture_tree("placed-tests");
    PlacedTestsFixture::link(
        &sandbox,
        "stock/src/borrowed.knv",
        "../tests/deep/counting.knv",
    );
    let check = sandbox.compiler_in("stock", &["check", "src/borrowed.knv"]);
    assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn check_warns_of_each_test_outside_the_tests_directory() {
    let sandbox = Sandbox::admitted("placed_tests_check").with_fixture_tree("placed-tests");
    let check = sandbox.compiler_in("stock", &["check"]);
    assert_snapshot!(check.assert_exit_code(0).stderr());
}
