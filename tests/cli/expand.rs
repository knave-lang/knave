use crate::support::programs::GREETING;
use crate::support::sandbox::Sandbox;

#[test]
fn expand_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("expand_closed_pipe").with_file("greeting.knv", GREETING);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["expand", "greeting.knv"])
        .assert_silent_success();
}

#[test]
fn expand_prints_kernel_forms() {
    let sandbox = Sandbox::admitted("expand").with_file("greeting.knv", GREETING);
    let expand = sandbox.compiler(&["expand", "greeting.knv"]);
    assert_eq!(
        expand.assert_exit_code(0).stdout(),
        "(def main (fn () ((rust \"println!(\\\"hello from the sandbox\\\")\" (where () (fn () unit))))))\n"
    );
}
