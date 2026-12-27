use crate::support::outcome::Outcome;
use crate::support::programs::UNBOUND_NAME;
use crate::support::sandbox::Sandbox;

#[test]
fn color_diagnostics_on_a_terminal() {
    let sandbox = Sandbox::admitted("color_terminal").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_on_a_terminal(&[("TERM", "xterm")], &["check", "unbound.knv"]);
    assert!(check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_on_a_dumb_terminal() {
    let sandbox = Sandbox::admitted("color_dumb").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_on_a_terminal(&[("TERM", "dumb")], &["check", "unbound.knv"]);
    assert!(
        check.stdout().contains("error[L0201]"),
        "{}",
        check.stdout()
    );
    assert!(!check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_on_a_terminal_when_clicolor_is_zero() {
    let sandbox = Sandbox::admitted("color_clicolor").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("TERM", "xterm"), ("CLICOLOR", "0")];
    let check = sandbox.compiler_on_a_terminal(&environment, &["check", "unbound.knv"]);
    assert!(
        check.stdout().contains("error[L0201]"),
        "{}",
        check.stdout()
    );
    assert!(!check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_on_a_terminal_when_no_color_is_set() {
    let sandbox = Sandbox::admitted("color_no_color").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("TERM", "xterm"), ("NO_COLOR", "1")];
    let check = sandbox.compiler_on_a_terminal(&environment, &["check", "unbound.knv"]);
    assert!(
        check.stdout().contains("error[L0201]"),
        "{}",
        check.stdout()
    );
    assert!(!check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_written_to_a_file_from_a_terminal() {
    let sandbox = Sandbox::admitted("color_file").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["check", "unbound.knv", "2>", "errors.log"];
    sandbox.compiler_on_a_terminal(&[("TERM", "xterm")], &arguments);
    let errors = sandbox.written_file("errors.log");
    assert!(errors.contains("error[L0201]"), "{errors}");
    assert!(!errors.contains(Outcome::ESCAPE), "{errors}");
}

#[test]
fn color_stays_off_diagnostics_in_a_pipe() {
    let sandbox = Sandbox::admitted("color_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_with_colors(&[("TERM", "xterm")], &["check", "unbound.knv"]);
    assert!(
        !check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_diagnostics_in_a_pipe_when_clicolor_force_is_set() {
    let sandbox = Sandbox::admitted("color_force").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_with_colors(&[("CLICOLOR_FORCE", "1")], &["check", "unbound.knv"]);
    assert!(
        check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_no_color_wins_over_clicolor_force() {
    let sandbox = Sandbox::admitted("color_no_color_force").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")];
    let check = sandbox.compiler_with_colors(&environment, &["check", "unbound.knv"]);
    assert!(
        !check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_always_colors_diagnostics_in_a_pipe() {
    let sandbox = Sandbox::admitted("color_always").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_with_colors(&[], &["--color", "always", "check", "unbound.knv"]);
    assert!(
        check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_never_wins_over_clicolor_force_after_the_subcommand() {
    let sandbox = Sandbox::admitted("color_never").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("CLICOLOR_FORCE", "1")];
    let check =
        sandbox.compiler_with_colors(&environment, &["check", "unbound.knv", "--color=never"]);
    assert!(
        !check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_never_keeps_the_help_plain_before_the_subcommand() {
    let sandbox = Sandbox::admitted("color_never_help");
    let environment = [("CLICOLOR_FORCE", "1")];
    let help = sandbox.compiler_with_colors(&environment, &["--color", "never", "--help"]);
    assert!(
        !help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}

#[test]
fn color_never_keeps_the_help_plain_after_the_subcommand() {
    let sandbox = Sandbox::admitted("color_never_command_help");
    let environment = [("CLICOLOR_FORCE", "1")];
    let help = sandbox.compiler_with_colors(&environment, &["check", "--help", "--color=never"]);
    assert!(
        !help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}

#[test]
fn color_always_colors_the_help_after_the_subcommand() {
    let sandbox = Sandbox::admitted("color_always_command_help");
    let help = sandbox.compiler_with_colors(&[], &["check", "--help", "--color", "always"]);
    assert!(
        help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}

#[test]
fn color_never_keeps_a_usage_error_plain() {
    let sandbox = Sandbox::admitted("color_never_usage");
    let environment = [("CLICOLOR_FORCE", "1")];
    let usage = sandbox.compiler_with_colors(&environment, &["--color", "never", "nonsense"]);
    assert!(
        !usage.assert_exit_code(2).stderr_is_colored(),
        "{}",
        usage.stderr()
    );
}

#[test]
fn color_always_colors_a_usage_error() {
    let sandbox = Sandbox::admitted("color_always_usage");
    let usage = sandbox.compiler_with_colors(&[], &["--color", "always", "nonsense"]);
    assert!(
        usage.assert_exit_code(2).stderr_is_colored(),
        "{}",
        usage.stderr()
    );
}

#[test]
fn color_after_the_end_of_options_is_not_read() {
    let sandbox = Sandbox::admitted("color_after_end");
    let usage = sandbox.compiler_with_colors(&[], &["nonsense", "--", "--color", "always"]);
    assert!(
        !usage.assert_exit_code(2).stderr_is_colored(),
        "{}",
        usage.stderr()
    );
}

#[test]
fn color_with_an_unknown_value_is_a_usage_error_under_auto() {
    let sandbox = Sandbox::admitted("color_unknown").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("CLICOLOR_FORCE", "1")];
    let arguments = ["--color", "sometimes", "check", "unbound.knv"];
    let forced = sandbox.compiler_with_colors(&environment, &arguments);
    let piped = sandbox.compiler_with_colors(&[], &arguments);
    assert!(
        forced.assert_exit_code(2).stderr().contains("sometimes"),
        "{}",
        forced.stderr()
    );
    assert!(forced.stderr_is_colored(), "{}", forced.stderr());
    assert!(
        !piped.assert_exit_code(2).stderr_is_colored(),
        "{}",
        piped.stderr()
    );
}

#[test]
fn color_follows_the_last_color_argument() {
    let sandbox = Sandbox::admitted("color_last");
    let arguments = ["--color", "always", "check", "--help", "--color", "never"];
    let help = sandbox.compiler_with_colors(&[], &arguments);
    assert!(
        !help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}
