use crate::support::fake_tools::{CRASHING_RUSTC, PASSTHROUGH_RUSTFMT};
use crate::support::outcome::Outcome;
use crate::support::panicking_program::PanickingProgram;
use crate::support::programs::GREETING;
use crate::support::projects::{PROJECT, PROJECT_HELPER, PROJECT_SCRIPT};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const PRINTS_A: &str = "(defn main () (println \"A\"))\n";
const PRINTS_B: &str = "(defn main () (println \"B\"))\n";
const RUSTC_SYNTAX_ERROR: &str = "(def doubled-sign (rust \"{0} + + 1\" (fn (i64) i64)))\n\n(defn main ()\n  (println (doubled-sign 1)))\n";
const INTERRUPTED_RUSTC: &str = "#!/bin/sh\nkill -INT $$\n";
const MILLION_LINES: &str = "(defn main ()\n  (for-each (range 0 1000000) (fn (i) (println i))))\n";
const PROMPT_THEN_READ_LINE: &str = "(defn main ()\n  (print \"who? \")\n  (prn (read-line)))\n";
const PROMPT_THEN_SLURP: &str = "(defn main ()\n  (print \"who? \")\n  (prn (slurp stdin)))\n";
const PROMPT_THEN_SLURP_ANY_SOURCE: &str = "(type load (where ((s source)) (fn ((ref s)) (result string io-error))))\n(defn load (input) (slurp input))\n\n(defn main ()\n  (print \"who? \")\n  (prn (load stdin)))\n";
const COUNT_INPUT_LINES: &str = "(defn main ()\n  (println (count (take (line-seq stdin) 2))))\n";

#[test]
fn a_release_build_panics_at_the_source_location() {
    let sandbox = PanickingProgram::new("release_panic_location").sandbox;
    sandbox
        .compiler(&["build", "--release", "halves.knv", "-o", "halves"])
        .assert_exit_code(0);
    let run = Outcome::of(
        sandbox
            .command(&sandbox.directory.join("halves"), &[])
            .env_remove(PanickingProgram::BACKTRACE_VARIABLE),
    );
    assert_eq!(run.assert_exit_code(101).stderr(), PanickingProgram::REPORT);
}

#[test]
fn build_writes_the_program_under_the_build_directory() {
    let sandbox = Sandbox::admitted("build_default").with_file("greeting.knv", GREETING);
    sandbox
        .compiler(&["build", "greeting.knv"])
        .assert_exit_code(0);
    let greeting = sandbox.built_program(Sandbox::built_path("greeting.knv/greeting"));
    assert_eq!(
        greeting.assert_exit_code(0).stdout(),
        "hello from the sandbox\n"
    );
}

#[test]
fn build_keeps_entries_with_the_same_stem_apart() {
    let sandbox = Sandbox::admitted("build_same_stem")
        .with_file("a/program.knv", PRINTS_A)
        .with_file("b/program.knv", PRINTS_B);
    sandbox
        .compiler(&["build", "a/program.knv"])
        .assert_exit_code(0);
    sandbox
        .compiler(&["build", "b/program.knv"])
        .assert_exit_code(0);
    let first = sandbox.built_program(Sandbox::built_path("a/program.knv/program"));
    let second = sandbox.built_program(Sandbox::built_path("b/program.knv/program"));
    assert_eq!(first.assert_exit_code(0).stdout(), "A\n");
    assert_eq!(second.assert_exit_code(0).stdout(), "B\n");
}

#[test]
fn build_keeps_an_entry_apart_from_a_directory_of_its_stem_in_either_order() {
    for (first, second) in [
        ("x/program.knv", "x/program/program.knv"),
        ("x/program/program.knv", "x/program.knv"),
    ] {
        let sandbox = Sandbox::admitted("build_stem_directory")
            .with_file("x/program.knv", PRINTS_A)
            .with_file("x/program/program.knv", PRINTS_B);
        sandbox.compiler(&["build", first]).assert_exit_code(0);
        sandbox.compiler(&["build", second]).assert_exit_code(0);
        let entry = sandbox.built_program(Sandbox::built_path("x/program.knv/program"));
        let nested = sandbox.built_program(Sandbox::built_path("x/program/program.knv/program"));
        assert_eq!(entry.assert_exit_code(0).stdout(), "A\n");
        assert_eq!(nested.assert_exit_code(0).stdout(), "B\n");
    }
}

#[test]
fn build_mirrors_an_entry_outside_the_working_directory() {
    let sandbox = Sandbox::admitted("build_outside")
        .with_file("shared/program.knv", PRINTS_A)
        .with_file("work/empty", "");
    sandbox
        .compiler_in("work", &["build", "../shared/program.knv"])
        .assert_exit_code(0);
    let program =
        sandbox.built_program(sandbox.outside_build_path("work", "shared/program.knv/program"));
    assert_eq!(program.assert_exit_code(0).stdout(), "A\n");
}

#[test]
fn built_program_stops_quietly_when_its_reader_closes_stdout() {
    let sandbox = Sandbox::admitted("closed_stdout").with_file("count.knv", MILLION_LINES);
    sandbox
        .compiler(&["build", "count.knv"])
        .assert_exit_code(0);
    let count = sandbox.built_program_read_for_one_line(Sandbox::built_path("count.knv/count"));
    assert_eq!(count.assert_quiet_stop().stdout(), "0\n");
}

#[test]
fn built_program_shows_a_prompt_before_it_reads_a_line() {
    let sandbox =
        Sandbox::admitted("prompt_before_read").with_file("who.knv", PROMPT_THEN_READ_LINE);
    sandbox.compiler(&["build", "who.knv"]).assert_exit_code(0);
    let shown =
        sandbox.built_program_output_before_its_input(Sandbox::built_path("who.knv/who"), "Ada\n");
    assert_eq!(shown, "who? ");
}

#[test]
fn built_program_shows_a_prompt_before_it_slurps_its_input() {
    let sandbox = Sandbox::admitted("prompt_before_slurp").with_file("who.knv", PROMPT_THEN_SLURP);
    sandbox.compiler(&["build", "who.knv"]).assert_exit_code(0);
    let shown =
        sandbox.built_program_output_before_its_input(Sandbox::built_path("who.knv/who"), "Ada\n");
    assert_eq!(shown, "who? ");
}

#[test]
fn built_program_shows_a_prompt_before_it_slurps_any_source() {
    let sandbox = Sandbox::admitted("prompt_before_source")
        .with_file("who.knv", PROMPT_THEN_SLURP_ANY_SOURCE);
    sandbox.compiler(&["build", "who.knv"]).assert_exit_code(0);
    let shown =
        sandbox.built_program_output_before_its_input(Sandbox::built_path("who.knv/who"), "Ada\n");
    assert_eq!(shown, "who? ");
}

#[test]
fn built_program_ends_its_input_lines_after_a_failed_read() {
    let sandbox = Sandbox::admitted("failed_read").with_file("lines.knv", COUNT_INPUT_LINES);
    sandbox
        .compiler(&["build", "lines.knv"])
        .assert_exit_code(0);
    let lines = sandbox.built_program_reading_its_directory(Sandbox::built_path("lines.knv/lines"));
    assert_eq!(lines.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn build_writes_the_program_to_the_output_path() {
    let sandbox = Sandbox::admitted("build_output").with_file("greeting.knv", GREETING);
    sandbox
        .compiler(&["build", "greeting.knv", "-o", "bin/hello"])
        .assert_exit_code(0);
    let greeting = sandbox.built_program("bin/hello");
    assert_eq!(
        greeting.assert_exit_code(0).stdout(),
        "hello from the sandbox\n"
    );
}

#[test]
fn build_reports_rustc_errors_as_program_errors() {
    let sandbox = Sandbox::admitted("build_rustc_error").with_file("sign.knv", RUSTC_SYNTAX_ERROR);
    let build = sandbox.compiler(&["build", "sign.knv"]);
    assert!(
        build
            .assert_exit_code(1)
            .stderr()
            .contains("note: reported by rustc")
    );
}

#[test]
fn build_without_rustc_is_a_usage_error() {
    let sandbox = Sandbox::admitted("build_without_rustc")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let build = sandbox.compiler_with_path("tools", &["build", "greeting.knv"]);
    assert!(
        build
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot run rustc")
    );
}

#[test]
fn build_cannot_write_under_a_file() {
    let sandbox = Sandbox::admitted("build_under_file")
        .with_file("greeting.knv", GREETING)
        .with_file("blocker", "");
    let build = sandbox.compiler(&["build", "greeting.knv", "-o", "blocker/program"]);
    assert!(
        build
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot create `blocker`")
    );
}

#[test]
fn build_reports_a_rustc_failure_without_diagnostics() {
    let sandbox = Sandbox::admitted("build_rustc_crash")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustc", CRASHING_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let build = sandbox.compiler_with_path("tools", &["build", "greeting.knv"]);
    assert_snapshot!(build.assert_exit_code(1).stderr());
}

#[test]
fn build_stops_quietly_when_rustc_is_interrupted() {
    let sandbox = Sandbox::admitted("build_rustc_interrupted")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustc", INTERRUPTED_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let build = sandbox.compiler_with_path("tools", &["build", "greeting.knv"]);
    assert_eq!(build.assert_exit_code(130).stderr(), "");
}

#[test]
fn build_writes_a_project_under_its_root_with_the_project_name() {
    let sandbox = Sandbox::admitted("project_build").with_project(PROJECT);
    sandbox.compiler_in("src", &["build"]).assert_exit_code(0);
    let greeter = sandbox.built_program(Sandbox::project_program("greeter"));
    assert_eq!(greeter.assert_exit_code(0).stdout(), "hi!\n");
}

#[test]
fn building_a_file_beside_the_entry_leaves_the_project_program_alone() {
    let sandbox = Sandbox::admitted("project_build_script")
        .with_project(PROJECT)
        .with_file("tools/script.knv", PROJECT_SCRIPT)
        .with_file("tools/helper.knv", PROJECT_HELPER);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    sandbox
        .compiler(&["build", "tools/script.knv"])
        .assert_exit_code(0);
    let greeter = sandbox.built_program(Sandbox::project_program("greeter"));
    assert_eq!(greeter.assert_exit_code(0).stdout(), "hi!\n");
}
