use super::FORMATTED;
use crate::support::programs::UNCLOSED;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn fmt_exits_2_when_an_unreadable_file_follows_a_reader_error() {
    let sandbox =
        Sandbox::admitted("fmt_unreadable_after_reader_error").with_file("unclosed.knv", UNCLOSED);
    sandbox
        .compiler(&["fmt", "unclosed.knv", "missing.knv"])
        .assert_exit_code(2);
}

#[test]
fn fmt_of_a_missing_file_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_missing_file");
    let formatted = sandbox.compiler(&["fmt", "missing.knv"]);
    assert!(
        formatted
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn fmt_without_a_path_outside_a_project_is_a_usage_error() {
    let fmt = Sandbox::admitted("fmt_without_path").compiler(&["fmt"]);
    assert_snapshot!(fmt.assert_exit_code(2).stderr());
}

#[test]
fn fmt_of_standard_input_with_another_path_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_standard_input_and_path").with_file("done.knv", FORMATTED);
    let formatted = sandbox.compiler_reading(FORMATTED, &["fmt", "-", "done.knv"]);
    assert!(
        formatted
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: `-` reads standard input")
    );
}

#[test]
fn fmt_of_unread_standard_input_with_another_path_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_unread_standard_input").with_file("done.knv", FORMATTED);
    let unread = vec![b' '; Sandbox::PIPE_OVERFLOWING_INPUT_BYTES];
    let formatted = sandbox.compiler_reading(unread, &["fmt", "-", "done.knv"]);
    assert!(
        formatted
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: `-` reads standard input")
    );
}

#[test]
fn fmt_with_a_stdin_path_but_no_standard_input_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_stdin_path_alone").with_file("done.knv", FORMATTED);
    sandbox
        .compiler(&["fmt", "--stdin-path", "done.knv", "done.knv"])
        .assert_exit_code(2);
}
