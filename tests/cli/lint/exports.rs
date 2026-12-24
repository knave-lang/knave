use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

struct ExportedForTestsFixture;

impl ExportedForTestsFixture {
    fn sandbox(name: &str) -> Sandbox {
        Sandbox::admitted(name).with_fixture_tree("lint/exported_for_tests")
    }
}

#[test]
fn lint_reports_each_export_of_a_program_that_only_tests_read() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_shop");
    let lint = sandbox.compiler_in("shop", &["lint"]);
    assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_reports_no_export_that_one_program_of_the_project_uses() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_programs");
    let lint = sandbox.compiler_in("programs", &["lint"]);
    assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_reports_each_library_export_that_its_root_leaves_out_and_only_tests_read() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_shelf");
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_keeps_silent_on_the_exports_of_a_written_library_root() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_written_root")
        .with_file(
            "shelf/project.knv",
            "(defproject shelf :lib \"src/shelf.knv\")\n",
        )
        .with_file(
            "shelf/src/shelf.knv",
            "(use lib label)\n(use marks mark pad stamp)\n\n(export label mark pad stamp)\n",
        );
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    assert_eq!(lint.assert_exit_code(0).stderr(), "");
}

#[cfg(unix)]
#[test]
fn lint_counts_a_reader_of_an_export_through_a_link_to_its_file() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_link").with_file(
        "shelf/src/stamping.knv",
        "(use aliased stamp)\n\n(export stamped)\n\n(defn stamped (count) (stamp count))\n",
    );
    std::os::unix::fs::symlink("marks.knv", sandbox.directory.join("shelf/src/aliased.knv"))
        .expect("the sandbox links a file");
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("`pad` is exported"), "{stderr}");
    assert!(!stderr.contains("`stamp`"), "{stderr}");
}

#[test]
fn lint_reports_no_export_for_tests_while_a_program_of_the_project_fails() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_failure")
        .with_file("shelf/src/broken.knv", "(defn broken () (missing))\n");
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0201]"), "{stderr}");
    assert!(!stderr.contains("L0812"), "{stderr}");
}

#[test]
fn lint_reports_no_export_for_tests_outside_a_project() {
    let sandbox = Sandbox::admitted("lint_exported_for_tests_loose")
        .with_file(
            "price.knv",
            "(export spare)\n\n(defn spare (cents) (+ cents 1))\n",
        )
        .with_file(
            "pricing.knv",
            "(use price spare)\n\n(deftest adds-a-cent\n  (assert (= (spare 1) 2)))\n",
        );
    let lint = sandbox.compiler(&["lint", "pricing.knv"]);
    assert_eq!(lint.assert_exit_code(0).stderr(), "");
}
