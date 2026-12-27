use std::path::Path;

use knave::build::EmittedFormatting;

use crate::support::outcome::Outcome;
use crate::support::panicking_program::PanickingProgram;
use crate::support::programs::{GREETING, MISTYPED_SUM, OTHER_DEFINITION_FAILS};
use crate::support::sandbox::Sandbox;

const BOUND_MODULE: &str = "(export person)\n\n(defstruct person :name string)\n";
const BOUND_ENTRY: &str = "(use other/person person)\n\n(deftrait same\n  (rust \"std::ops::Add\")\n  i64\n  (with i64 person))\n\n(type matches (where ((a (same person))) (fn (a) bool)))\n(defn matches (x) true)\n\n(defn main () (println (matches 1)))\n";
const MOVED_VECTOR: &str =
    "(defn main ()\n  (local v (vec 1 2))\n  (local w v)\n  (println (len v) (len w)))\n";

#[test]
fn emit_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("emit_closed_pipe").with_file("greeting.knv", GREETING);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["emit", "greeting.knv"])
        .assert_silent_success();
}

#[test]
fn emit_qualifies_a_struct_named_in_a_bound() {
    let sandbox = Sandbox::admitted("bound_import")
        .with_file("bound.knv", BOUND_ENTRY)
        .with_file("other/person.knv", BOUND_MODULE);
    let emitted = sandbox.compiler(&["emit", "bound.knv"]);
    let stdout = emitted.assert_exit_code(0).stdout();
    assert!(stdout.contains("std::ops::Add<crate::other::person::Person>"));
    assert!(stdout.contains("struct Person"));
}

#[test]
fn emit_waiving_ownership_refusals_writes_the_rust_of_a_refused_move() {
    let sandbox = Sandbox::admitted("emit_unowned_move").with_file("moved.knv", MOVED_VECTOR);
    sandbox
        .compiler(&["check", "moved.knv"])
        .assert_exit_code(1);
    sandbox.compiler(&["emit", "moved.knv"]).assert_exit_code(1);
    let emitted = sandbox.compiler(&["emit", "--waive-ownership-refusals", "moved.knv"]);
    let stdout = emitted.assert_exit_code(0).stdout();
    assert!(stdout.contains("let w: Vec<i64> = v;"));
}

#[test]
fn emit_waiving_ownership_refusals_still_reports_a_type_error() {
    let sandbox = Sandbox::admitted("emit_unowned_mistyped").with_file("sum.knv", MISTYPED_SUM);
    let emitted = sandbox.compiler(&["emit", "--waive-ownership-refusals", "sum.knv"]);
    assert!(emitted.assert_exit_code(1).stdout().is_empty());
}

#[test]
fn emit_help_hides_the_flag_that_waives_ownership_refusals() {
    let help = Sandbox::admitted("emit_help_hidden").compiler(&["emit", "--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("ownership"));
}

#[test]
fn emitted_rust_compiles_alone_and_panics_at_the_source_location() {
    let program = PanickingProgram::new("emitted_panic_location");
    let emit = program.sandbox.compiler(&["emit", "halves.knv"]);
    let emitted = emit.assert_exit_code(0).stdout();
    let sandbox = program.sandbox.with_file("emitted.rs", &emitted);
    let rustc = ["--edition", "2024", "--cap-lints", "allow", "emitted.rs"];
    Outcome::of(&mut sandbox.command(Path::new("rustc"), &rustc)).assert_exit_code(0);
    let binary = sandbox.directory.join("emitted");
    let run = Outcome::of(
        sandbox
            .command(&binary, &[])
            .env_remove(PanickingProgram::BACKTRACE_VARIABLE),
    );
    assert_eq!(run.assert_exit_code(101).stderr(), PanickingProgram::REPORT);
    let table = emitted.lines().last().expect("the emitted Rust has lines");
    assert!(
        table.starts_with("impl crate::rt::PanicReport {"),
        "{table}"
    );
}

#[test]
fn emit_prints_the_generated_rust() {
    let sandbox = Sandbox::admitted("emit").with_file("greeting.knv", GREETING);
    let emit = sandbox.compiler(&["emit", "greeting.knv"]);
    assert!(emit.assert_exit_code(0).stdout().contains("fn main() {"));
}

#[test]
fn emit_reads_the_rustfmt_time_limit_before_checking() {
    let sandbox = Sandbox::admitted("emit_limit_before_check")
        .with_file("mistyped.knv", OTHER_DEFINITION_FAILS);
    let emit = sandbox.compiler_with_rustfmt_time_limit_value("soon", &["emit", "mistyped.knv"]);
    let stderr = emit.assert_exit_code(2).stderr();
    assert!(
        stderr.contains(&EmittedFormatting::time_limit_variable()),
        "{stderr}"
    );
}

#[test]
fn library_examples_check_without_emitting_or_checking_the_project() {
    let sandbox = Sandbox::admitted("library_examples_emit").with_fixture_tree("libraries");
    let emit = sandbox.compiler_in("library-examples-app", &["emit"]);
    let emitted = emit.assert_exit_code(0).stdout();
    let (program, _) = emitted
        .split_once("\nmod rt {")
        .expect("the program carries the runtime");
    assert!(!emitted.contains("check_equal"), "{emitted}");
    assert!(!program.contains("|| {"), "{emitted}");
}
