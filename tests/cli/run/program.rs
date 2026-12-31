use crate::support::fake_tools::{PASSTHROUGH_RUSTFMT, SILENT_RUSTC};
use crate::support::outcome::Outcome;
use crate::support::programs::{GREETING, UNBOUND_NAME};
use crate::support::sandbox::Sandbox;

const ECHO: &str = "(def first-argument (rust \"std::env::args().nth(1).unwrap_or_default()\" string))\n\n(defn main ()\n  (println first-argument))\n";
const EXIT_THREE: &str =
    "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n\n(defn main ()\n  (exit 3))\n";
const MAIN_ERROR: &str =
    "(defn main ()\n  (let-try (text (slurp \"missing.txt\"))\n    (do (println text) (ok 0))))\n";
const MAIN_IN_PRELUDE: &str = "(def print-it (rust \"println!(\\\"hi\\\")\" (fn () unit)))\n\n(def main (fn () (print-it)))\n";
const THOUSAND_LINES: &str = "(defn main ()\n  (for-each (range 0 1000) (fn (i) (println i))))\n";
const ABORT: &str =
    "(def abort (rust \"std::process::abort()\" (fn () unit)))\n\n(defn main ()\n  (abort))\n";
const LOCK_BESIDE_AN_INCLUDED_TEXT: &str = r#"
(deftype cell (rust "&'static std::sync::Mutex<i64>"))
(deftype guard (rust "std::sync::MutexGuard<'static, i64>"))
(def new-cell (rust "&*Box::leak(Box::new(std::sync::Mutex::new(7)))" (fn () cell)))
(def lock-it (rust "(*{0}).lock().unwrap()" (fn ((ref cell)) guard)))
(def free? (rust "{0}.try_lock().is_ok()" (fn ((ref cell)) bool)))
(def peek (rust "std::convert::identity({0})" (where (t) (fn ((ref t)) (ref t)))))
(defn main ()
  (let (c (new-cell))
    (let (seen (peek (lock-it c)))
      (println (free? c) (rust "include!(\"<included>\")" i64)))))
"#;
const TRAIT_SHARED_VECTOR: &str = "(defstruct odometer :offset i64)\n\n(deftrait mileage\n  (first-reading (fn ((ref self) (ref (vec i64))) i64)))\n\n(impl mileage odometer\n  (first-reading (o readings) (+ (:offset o) (at readings 0))))\n\n(defn main ()\n  (println (first-reading (->odometer :offset 10) (vec 1200))))\n";
const TRAIT_METHOD_NAMED_WITH_ITS_MODULE: &str = "(deftrait push\n  (label! (fn ((mut self) int) unit)))\n\n(impl push (vec int)\n  (label! (labels label) (push! labels label)))\n\n(defn main ()\n  (local labels (vec 1 2))\n  (label! labels 7)\n  (println (len labels)))\n";

#[test]
fn run_keeps_its_exit_code_when_its_error_reader_closes() {
    let sandbox = Sandbox::admitted("run_closed_error_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["run", "unbound.knv"];
    sandbox.assert_exit_code_with_a_closed_error_pipe(&arguments, 1);
}

#[test]
fn run_finds_main_in_an_entry_named_prelude() {
    let sandbox =
        Sandbox::admitted("entry_named_prelude").with_file("prelude.knv", MAIN_IN_PRELUDE);
    let run = sandbox.compiler(&["run", "prelude.knv"]);
    run.assert_exit_code(0);
    assert_eq!(run.stdout(), "hi\n");
}

#[test]
fn run_keeps_a_trait_method_vector_parameter_as_written() {
    let sandbox = Sandbox::admitted("trait_vector").with_file("mileage.knv", TRAIT_SHARED_VECTOR);
    let run = sandbox.compiler(&["run", "mileage.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "1210\n");
}

#[test]
fn a_file_that_rust_text_includes_may_name_a_local() {
    let sandbox = Sandbox::admitted("included_text").with_file("part.rs", "**seen");
    let included = sandbox.directory.join("part.rs").display().to_string();
    let source = LOCK_BESIDE_AN_INCLUDED_TEXT.replace("<included>", &included);
    let run = sandbox
        .with_file("lock.knv", &source)
        .compiler(&["run", "lock.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "false7\n");
}

#[test]
fn a_module_may_have_the_name_of_the_runtime() {
    let sandbox = Sandbox::admitted("module_named_rt")
        .with_file(
            "rt.knv",
            "(export half)\n\n(defn half (number) (/ number 2))\n",
        )
        .with_file(
            "main.knv",
            "(use rt half)\n\n(defn main () (println (half 6)))\n",
        );
    let run = sandbox.compiler(&["run", "main.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "3\n");
}

#[test]
fn a_file_whose_name_starts_with_a_digit_may_give_its_name_to_a_trait_method() {
    let sandbox = Sandbox::admitted("trait_method_in_a_file_that_starts_with_a_digit")
        .with_file("2048.knv", TRAIT_METHOD_NAMED_WITH_ITS_MODULE);
    let run = sandbox.compiler(&["run", "2048.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "3\n");
}

#[test]
fn run_prints_the_program_output() {
    let sandbox = Sandbox::admitted("run").with_file("greeting.knv", GREETING);
    let run = sandbox.compiler(&["run", "--release", "greeting.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hello from the sandbox\n");
}

#[test]
fn run_passes_the_arguments_after_the_separator() {
    let sandbox = Sandbox::admitted("run_arguments").with_file("echo.knv", ECHO);
    let run = sandbox.compiler(&["run", "echo.knv", "--", "fake-argument"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "fake-argument\n");
}

#[test]
fn run_exits_with_the_program_exit_code() {
    let sandbox = Sandbox::admitted("run_exit_code").with_file("exit.knv", EXIT_THREE);
    sandbox.compiler(&["run", "exit.knv"]).assert_exit_code(3);
}

#[test]
fn run_dies_by_sigpipe_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("run_closed_pipe").with_file("lines.knv", THOUSAND_LINES);
    let run = sandbox.compiler_writing_to_a_closed_pipe(&["run", "lines.knv"]);
    assert_eq!(run.assert_killed_by(Outcome::SIGPIPE).stderr(), "");
}

#[test]
fn run_dies_by_the_signal_that_kills_the_program() {
    let sandbox = Sandbox::admitted("run_abort").with_file("abort.knv", ABORT);
    let run = sandbox.compiler(&["run", "abort.knv"]);
    assert_eq!(run.assert_killed_by(Outcome::SIGABRT).stderr(), "");
}

#[test]
fn run_dies_by_the_program_signal_that_it_inherits_blocked() {
    let sandbox = Sandbox::admitted("run_abort_blocked").with_file("abort.knv", ABORT);
    sandbox
        .compiler_blocking_sigabrt(&["run", "abort.knv"])
        .assert_killed_by(Outcome::SIGABRT);
}

#[test]
fn run_prints_a_main_error_with_display_and_exits_one() {
    let sandbox = Sandbox::admitted("run_main_error").with_file("main_error.knv", MAIN_ERROR);
    let run = sandbox.compiler(&["run", "main_error.knv"]);
    run.assert_exit_code(1);
    let stderr = run.stderr();
    assert!(
        stderr.contains("No such file or directory"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("Os {"), "stderr: {stderr}");
}

#[test]
fn run_reports_a_program_that_cannot_start() {
    let sandbox = Sandbox::admitted("run_missing_program")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustc", SILENT_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let run = sandbox.compiler_with_path("tools", &["run", "greeting.knv"]);
    assert!(run.assert_exit_code(2).stderr().starts_with(&format!(
        "error: cannot run `{}`",
        Sandbox::built_path("greeting.knv/greeting").display()
    )));
}
