use crate::support::placed_tests_fixture::PlacedTestsFixture;
use crate::support::snapshots::assert_snapshot;

#[test]
fn lint_keeps_silent_on_a_test_in_a_library_under_the_tasks_directory() {
    let sandbox = PlacedTestsFixture::with_valid_entries("placed_tests_task_library");
    let lint = sandbox.compiler_in("stock", &["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("restocks-a-shelf"), "{stderr}");
    assert!(!stderr.contains("counts-crates"), "{stderr}");
}

#[test]
fn lint_warns_of_a_source_link_into_the_tests_directory() {
    let sandbox = PlacedTestsFixture::with_valid_entries("placed_tests_source_link").with_file(
        "stock/src/main.knv",
        "(use borrowed)\n(use units restock)\n\n(defn main () (println (restock 1 3)))\n",
    );
    PlacedTestsFixture::link(
        &sandbox,
        "stock/src/borrowed.knv",
        "../tests/deep/counting.knv",
    );
    let lint = sandbox.compiler_in("stock", &["lint", "src/borrowed.knv"]);
    assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_warns_of_each_test_outside_the_tests_directory() {
    let sandbox = PlacedTestsFixture::with_valid_entries("placed_tests_lint");
    let lint = sandbox.compiler_in("stock", &["lint"]);
    assert_snapshot!(lint.assert_exit_code(1).stderr());
}
