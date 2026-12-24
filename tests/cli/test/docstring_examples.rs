use crate::support::programs::BARE_ARROW_AND_TILDE_FENCE;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const FAILING_DOC_EXAMPLE: &str = r#"(defn twice (x)
  "Doubles a number.

  (twice 3)
  => 7"
  (* 2 x))
"#;

#[test]
fn test_reads_a_bare_arrow_as_prose_and_a_tilde_block_as_a_fence() {
    let sandbox = Sandbox::admitted("test_bare_arrow_tilde_fence")
        .with_file("pick.knv", BARE_ARROW_AND_TILDE_FENCE);
    sandbox.compiler(&["test", "pick.knv"]).assert_exit_code(0);
}

#[test]
fn test_reports_a_failing_docstring_example_at_its_line() {
    let sandbox = Sandbox::admitted("test_doc_example").with_file("twice.knv", FAILING_DOC_EXAMPLE);
    let test = sandbox.compiler(&["test", "twice.knv"]);
    assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_selects_a_docstring_example_by_its_full_name() {
    let sandbox = Sandbox::admitted("test_doc_filter").with_file("twice.knv", FAILING_DOC_EXAMPLE);
    let test = sandbox.compiler(&["test", "twice.knv", "--exact", "twice/doc:twice"]);
    assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_filter_runs_only_docstring_examples() {
    let source = format!(
        "(use prelude/test assert deftest)\n\n(deftest plain (assert true))\n\n{FAILING_DOC_EXAMPLE}"
    );
    let sandbox = Sandbox::admitted("test_doc_only").with_file("twice.knv", &source);
    let test = sandbox.compiler(&["test", "twice.knv", "--filter", "doc:"]);
    assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_runs_a_docstring_example_with_crlf_line_endings() {
    let sandbox = Sandbox::admitted("test_doc_crlf").with_file(
        "twice.knv",
        "(defn twice (x)\r\n  \"Doubles.\r\n\r\n  (twice 3)\r\n  => several forms ...\r\n  (twice 1)\r\n  => 2\"\r\n  (* 2 x))\r\n",
    );
    sandbox.compiler(&["test", "twice.knv"]).assert_exit_code(0);
}

#[test]
fn test_accepts_a_thousand_docstrings_without_a_docstring_example() {
    let source: String = (0..1100)
        .map(|number| format!("(defn term-{number} (x) \"Documented.\" x)\n"))
        .collect();
    let sandbox = Sandbox::admitted("test_doc_many").with_file("many.knv", &source);
    sandbox.compiler(&["test", "many.knv"]).assert_exit_code(0);
}

#[test]
fn test_runs_two_hundred_docstring_examples_in_one_paragraph() {
    let examples: String = (0..200).map(|_| "  (twice 1)\n  => 2\n").collect();
    let source = format!("(defn twice (x)\n  \"Doubles.\n\n{examples}\"\n  (* 2 x))\n");
    let sandbox = Sandbox::admitted("test_doc_paragraph").with_file("twice.knv", &source);
    sandbox.compiler(&["test", "twice.knv"]).assert_exit_code(0);
}

#[test]
fn test_calls_only_the_project_own_tests() {
    let sandbox = Sandbox::admitted("test_own_tests").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("own-tests-app", &["test"]);
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest app/uses-double ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_module_that_asks_for_library_examples_runs_only_its_own_tests() {
    let sandbox = Sandbox::admitted("test_asks_library").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("asks-library-app", &["test"]);
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest app/runs ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_checks_the_docstring_examples_of_a_library() {
    let sandbox = Sandbox::admitted("test_library_doc").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("doc-checked-app", &["test"]);
    assert!(
        test.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0401]: mismatched types\n --> ../doc-checked/src/lib.knv:6:10\n")
    );
}

#[test]
fn test_reports_library_and_project_example_errors_together() {
    let sandbox = Sandbox::admitted("test_example_errors").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("unbound-example-app", &["test"]);
    let stderr = test.assert_exit_code(1).stderr();
    assert!(
        stderr.contains("cannot find `absent-in-project` in this scope\n --> tests/app.knv:7:4\n"),
        "{stderr}"
    );
    assert!(
        stderr.contains(
            "cannot find `absent-in-library` in this scope\n --> ../unbound-example/src/lib.knv:6:4\n"
        ),
        "{stderr}"
    );
}

#[test]
fn test_checks_the_tests_of_a_library() {
    let sandbox = Sandbox::admitted("test_library_test").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("test-checked-app", &["test"]);
    assert!(
        test.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0401]: mismatched types\n --> ../test-checked/src/lib.knv:8:22\n")
    );
}
