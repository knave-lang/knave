use std::path::Path;
use std::time::{Duration, Instant};

use knave::build::EmittedFormatting;

use crate::support::fake_tools::FAILING_RUSTFMT;
use crate::support::outcome::Outcome;
use crate::support::programs::GREETING;
use crate::support::sandbox::Sandbox;
#[cfg(target_os = "linux")]
use crate::support::sequential_lets::SequentialLets;
use crate::support::stack_limits::StackLimits;

const INTERRUPTED_RUSTFMT: &str = "#!/bin/sh\nkill -INT $$\n";
const STACK_REPORTING_RUSTFMT: &str = r#"#!/bin/sh
while read -r line; do :; done
echo "soft stack limit: $(ulimit -S -s) KiB" >&2
exit 1
"#;

#[test]
fn emit_without_rustfmt_prints_one_note_and_writes_unformatted_rust() {
    let sandbox = Sandbox::admitted("emit_without_rustfmt").with_file("greeting.knv", GREETING);
    let emit = sandbox.compiler_with_path("no-tools", &["emit", "greeting.knv"]);
    let emit = emit.assert_exit_code(0);
    assert!(emit.stdout().contains("fn main() {"));
    assert_eq!(emit.stderr().matches("note:").count(), 1);
    assert!(emit.stderr().contains("rustfmt"));
    assert!(emit.stderr().contains("unformatted"));
}

#[test]
fn emit_with_a_failing_rustfmt_prints_one_note_and_writes_unformatted_rust() {
    let sandbox = Sandbox::admitted("emit_failing_rustfmt")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustfmt", FAILING_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    let emit = emit.assert_exit_code(0);
    assert!(emit.stdout().contains("fn main() {"));
    assert_eq!(emit.stderr().matches("note:").count(), 1);
    assert!(
        emit.stderr().contains("rustfmt failed"),
        "stderr: {}",
        emit.stderr()
    );
}

struct NestedIfProgram;

impl NestedIfProgram {
    const DEPTH: usize = 25;

    fn source() -> String {
        let opening = "(if true ".repeat(Self::DEPTH);
        let closing = " 0)".repeat(Self::DEPTH);
        format!("(defn main ()\n  (println {opening}1{closing}))\n")
    }
}

#[test]
fn emit_stops_rustfmt_past_its_time_limit_and_writes_unformatted_rust() {
    let time_limit = Duration::from_millis(500);
    let sandbox = Sandbox::admitted("emit_rustfmt_time_limit")
        .with_file("nested.knv", &NestedIfProgram::source());
    let started = Instant::now();
    let emit = sandbox.compiler_with_rustfmt_time_limit(time_limit, &["emit", "nested.knv"]);
    assert!(started.elapsed() < time_limit + Duration::from_secs(5));
    let emit = emit.assert_exit_code(0);
    assert_eq!(emit.stderr().matches("note:").count(), 1);
    assert!(
        emit.stderr()
            .contains("rustfmt did not finish within 500ms"),
        "stderr: {}",
        emit.stderr()
    );
    assert_eq!(
        emit.stdout().matches("if true").count(),
        NestedIfProgram::DEPTH
    );
}

#[test]
fn emit_reports_an_entry_without_main() {
    let sandbox =
        Sandbox::admitted("emit_without_main").with_file("helper.knv", "(defn helper () 1)\n");
    let emit = sandbox.compiler(&["emit", "helper.knv"]);
    let stderr = emit.assert_exit_code(1).stderr();
    assert!(stderr.starts_with("error[L0601]: "), "{stderr}");
}

#[test]
fn emit_rejects_a_malformed_rustfmt_time_limit_as_a_usage_error() {
    let sandbox =
        Sandbox::admitted("emit_malformed_rustfmt_time_limit").with_file("greeting.knv", GREETING);
    let emit = sandbox.compiler_with_rustfmt_time_limit_value("soon", &["emit", "greeting.knv"]);
    let emit = emit.assert_exit_code(2);
    assert!(
        emit.stderr()
            .contains(&EmittedFormatting::time_limit_variable()),
        "stderr: {}",
        emit.stderr()
    );
}

#[test]
fn emit_stops_quietly_when_rustfmt_is_interrupted() {
    let sandbox = Sandbox::admitted("emit_rustfmt_interrupted")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustfmt", INTERRUPTED_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    assert_eq!(emit.assert_exit_code(130).stderr(), "");
}

#[test]
fn emit_stops_quietly_when_rustfmt_is_interrupted_before_it_reads_its_input() {
    let sandbox = Sandbox::admitted("emit_rustfmt_interrupted_before_reading")
        .with_file("greeting.knv", &Sandbox::pipe_overflowing_greeting())
        .with_executable("tools/rustfmt", INTERRUPTED_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    assert_eq!(emit.assert_exit_code(130).stderr(), "");
}

#[test]
fn emit_notes_a_rustfmt_that_fails_before_it_reads_its_input() {
    let sandbox = Sandbox::admitted("emit_rustfmt_failed_before_reading")
        .with_file("greeting.knv", &Sandbox::pipe_overflowing_greeting())
        .with_executable("tools/rustfmt", FAILING_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    assert!(
        emit.assert_exit_code(0).stderr().contains("Broken pipe"),
        "{}",
        emit.stderr()
    );
}

#[test]
fn emit_runs_rustfmt_with_the_hard_stack_limit() {
    let sandbox = Sandbox::admitted("emit_rustfmt_stack_limit")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustfmt", STACK_REPORTING_RUSTFMT);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["emit", "greeting.knv"]);
    command.env("PATH", sandbox.directory.join("tools"));
    let limits = StackLimits::default_below(16 * StackLimits::MEBIBYTE);
    let emit = Outcome::of(limits.imposed_on(&mut command));
    let stderr = emit.assert_exit_code(0).stderr();
    assert!(
        stderr.contains("rustfmt failed: soft stack limit: 16384 KiB;"),
        "{stderr}"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn emit_notes_a_rustfmt_stack_overflow_when_the_hard_limit_leaves_no_room() {
    let lets = SequentialLets { count: 25_000 };
    let sandbox =
        Sandbox::admitted("emit_long_body").with_file(SequentialLets::FILE, &lets.source());
    let emit = sandbox.compiler_with_stack_limits(
        StackLimits::DEFAULT_WITHOUT_ROOM,
        &["emit", SequentialLets::FILE],
    );
    let emit = emit.assert_exit_code(0);
    assert!(emit.stdout().contains("let x25000: i64 = step(x24999);"));
    let stderr = emit.stderr();
    assert_eq!(stderr.matches("note:").count(), 1, "{stderr}");
    assert!(stderr.contains("has overflowed its stack"), "{stderr}");
}
