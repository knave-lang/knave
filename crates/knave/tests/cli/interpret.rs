use crate::support::programs::GREETING;
use crate::support::sandbox::Sandbox;

const HELLO: &str = include_str!("../fixtures/interpret/hello.knv");
const FIBONACCI: &str = include_str!("../fixtures/interpret/fib.knv");
const TEXT_VIEW: &str = include_str!("../fixtures/interpret/text_view.knv");
const OVERFLOW: &str = include_str!("../fixtures/interpret/panic.knv");
const UNKNOWN_NATIVE: &str = include_str!("../fixtures/interpret/unknown_native.knv");

struct BothWays {
    sandbox: Sandbox,
}

impl BothWays {
    const PROGRAM: &'static str = "program.knv";

    fn of(name: &str, program: &str) -> Self {
        Self {
            sandbox: Sandbox::admitted(name).with_file(Self::PROGRAM, program),
        }
    }

    fn assert_agree(&self, exit_code: i32) {
        let interpreted = self.sandbox.compiler(&["interpret", Self::PROGRAM]);
        let compiled = self.sandbox.compiler(&["run", Self::PROGRAM]);
        assert_eq!(
            interpreted.assert_exit_code(exit_code).stdout(),
            compiled.assert_exit_code(exit_code).stdout()
        );
        assert_eq!(interpreted.stderr(), compiled.stderr());
    }
}

#[test]
fn interpret_prints_the_bytes_that_run_prints_for_hello() {
    BothWays::of("interpret_hello", HELLO).assert_agree(0);
}

#[test]
fn interpret_prints_the_bytes_that_run_prints_for_fib() {
    BothWays::of("interpret_fib", FIBONACCI).assert_agree(0);
}

#[test]
fn interpret_prints_the_bytes_that_run_prints_for_a_text_view() {
    BothWays::of("interpret_text_view", TEXT_VIEW).assert_agree(0);
}

#[test]
fn interpret_reports_a_panic_as_run_does() {
    BothWays::of("interpret_panic", OVERFLOW).assert_agree(101);
}

#[test]
fn interpret_reports_an_unknown_native_before_the_program_prints() {
    let sandbox = Sandbox::admitted("interpret_bogus").with_file("bogus.knv", UNKNOWN_NATIVE);
    let interpreted = sandbox.compiler(&["interpret", "bogus.knv"]);
    assert_eq!(interpreted.assert_exit_code(1).stdout(), "");
    let stderr = interpreted.stderr();
    assert!(stderr.starts_with("error[L0607]: the interpreter has no native `bogus`"));
    assert!(!stderr.contains("panicked"), "{stderr}");
}

#[test]
fn the_help_text_does_not_list_interpret() {
    let sandbox = Sandbox::admitted("interpret_help").with_file("greeting.knv", GREETING);
    let help = sandbox.compiler(&["--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("interpret"));
}
