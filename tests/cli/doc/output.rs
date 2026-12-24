use crate::support::programs::UNBOUND_NAME;
use crate::support::sandbox::Sandbox;

#[test]
fn doc_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("doc_closed_pipe");
    sandbox
        .compiler_writing_to_a_closed_pipe(&["doc", "if"])
        .assert_silent_success();
}

#[test]
#[cfg(target_os = "linux")]
fn doc_reports_a_standard_output_it_cannot_write() {
    let sandbox = Sandbox::admitted("doc_unwritable");
    let doc = sandbox.compiler_writing_to_a_full_device(&["doc", "if"]);
    assert!(
        doc.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write standard output: "),
        "{}",
        doc.stderr()
    );
}

#[test]
fn doc_keeps_its_exit_code_when_its_error_reader_closes() {
    let sandbox = Sandbox::admitted("doc_closed_error_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["doc", "--file", "unbound.knv", "main"];
    sandbox.assert_exit_code_with_a_closed_error_pipe(&arguments, 1);
}
