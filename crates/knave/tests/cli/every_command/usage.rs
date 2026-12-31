use crate::support::programs::{GREETING, PROMPT_DEFINITIONS, UNBOUND_NAME};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn help_lists_every_command() {
    let sandbox = Sandbox::admitted("help");
    let help = sandbox.compiler(&["--help"]);
    assert_snapshot!(help.assert_exit_code(0).stdout());
}

#[test]
fn help_of_a_command_lists_its_own_options_before_the_global_ones() {
    let sandbox = Sandbox::admitted("help_run");
    let help = sandbox.compiler(&["run", "--help"]);
    assert_snapshot!(help.assert_exit_code(0).stdout());
}

#[test]
fn no_command_runs_piped_inputs_as_repl_does() {
    let sandbox = Sandbox::admitted("no_command");
    let bare = sandbox.compiler_reading(PROMPT_DEFINITIONS, &[]);
    let repl = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["repl"]);
    assert_eq!(bare.transcript(), repl.transcript());
}

#[test]
fn no_command_takes_the_global_color_argument() {
    let sandbox = Sandbox::admitted("no_command_color");
    let bare = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["--color", "never"]);
    let repl = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["repl"]);
    assert_eq!(bare.transcript(), repl.transcript());
}

#[test]
fn unknown_command_is_a_usage_error() {
    let sandbox = Sandbox::admitted("unknown_command");
    sandbox.compiler(&["compile"]).assert_exit_code(2);
}

#[test]
fn signatures_is_an_unknown_command() {
    let sandbox = Sandbox::admitted("signatures_unknown").with_file("greeting.knv", GREETING);
    let signatures = sandbox.compiler(&["signatures", "greeting.knv"]);
    let stderr = signatures.assert_exit_code(2).stderr();
    assert_eq!(
        stderr.lines().next(),
        Some("error: unrecognized subcommand 'signatures'")
    );
}

#[test]
fn every_command_reports_program_errors() {
    let sandbox = Sandbox::admitted("program_errors").with_file("unbound.knv", UNBOUND_NAME);
    for command in ["expand", "emit", "build", "run"] {
        sandbox
            .compiler(&[command, "unbound.knv"])
            .assert_exit_code(1);
    }
}
