use crate::support::programs::PADDING_TESTS;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const UNIMPORTED_TESTS: &str = r#"(defn pad (text) (str " " text))

(deftest pads-a-letter (assert (= (pad "a") " a")))

(deftest pads-nothing (assert (= (pad "") "") "the empty string grows"))
"#;

#[test]
fn test_exits_zero_when_every_selected_test_passes() {
    let sandbox = Sandbox::admitted("test_pass").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--filter", "pads-a"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest padding/pads-a-letter ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_runs_tests_that_use_no_module() {
    let sandbox = Sandbox::admitted("test_without_use").with_file("padding.knv", UNIMPORTED_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv"]);
    assert_snapshot!(test.assert_exit_code(1).stdout());
}

#[test]
fn test_runs_the_tests_whose_full_name_contains_the_filter() {
    let sandbox = Sandbox::admitted("test_filter").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--filter", "padding/pads"]);
    assert_snapshot!(test.assert_exit_code(1).stdout());
}

#[test]
fn test_with_exact_runs_only_the_test_of_that_full_name() {
    let sandbox = Sandbox::admitted("test_exact").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--exact", "padding/pads-a-letter"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest padding/pads-a-letter ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_with_exact_runs_no_test_whose_name_only_contains_it() {
    let sandbox = Sandbox::admitted("test_exact_part").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--exact", "padding/pads"]);
    test.assert_exit_code(0);
    assert_eq!(test.stdout(), "running 0 tests\n0 passed, 0 failed\n");
    assert_eq!(test.stderr(), "note: no test is named `padding/pads`\n");
}

#[test]
fn test_notes_a_filter_that_matches_no_test() {
    let sandbox = Sandbox::admitted("test_no_match").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--filter", "trims"]);
    test.assert_exit_code(0);
    assert_eq!(test.stdout(), "running 0 tests\n0 passed, 0 failed\n");
    assert_eq!(test.stderr(), "note: no test name contains `trims`\n");
}

#[test]
fn test_of_a_program_without_tests_runs_none() {
    let sandbox =
        Sandbox::admitted("test_none").with_file("plain.knv", "(defn twice (x) (* 2 x))\n");
    let test = sandbox.compiler(&["test", "plain.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 0 tests\n0 passed, 0 failed\n"
    );
}

#[test]
fn test_points_a_bare_filter_to_the_filter_flag() {
    let sandbox = Sandbox::admitted("test_bare_filter").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "pads"]);
    assert_snapshot!(test.assert_exit_code(2).stderr());
}

#[test]
fn test_rejects_both_a_filter_and_exact() {
    let sandbox =
        Sandbox::admitted("test_filter_and_exact").with_file("padding.knv", PADDING_TESTS);
    sandbox
        .compiler(&[
            "test",
            "padding.knv",
            "--filter",
            "pads",
            "--exact",
            "padding/pads-nothing",
        ])
        .assert_exit_code(2);
}
