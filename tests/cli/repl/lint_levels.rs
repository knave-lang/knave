use crate::support::lints_fixture::LintsFixture;

#[test]
fn repl_accepts_a_definition_with_a_lint_of_no_level_and_prints_it() {
    let (stdout, stderr) = LintsFixture::repl(None);
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
    assert!(stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_accepts_a_definition_with_a_warned_lint_and_prints_it() {
    let (stdout, stderr) = LintsFixture::repl(Some("warn"));
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
    assert!(stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_accepts_a_definition_with_an_allowed_lint_and_prints_nothing() {
    let (stdout, stderr) = LintsFixture::repl(Some("allow"));
    assert!(!stderr.contains("L0803"), "{stderr}");
    assert!(stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_rejects_a_definition_with_a_denied_lint() {
    let (stdout, stderr) = LintsFixture::repl(Some("deny"));
    assert!(stderr.contains("error[L0803]"), "{stderr}");
    assert!(!stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_keeps_the_buffer_and_sets_nothing_aside_on_a_denied_lint() {
    let (stdout, stderr) = LintsFixture::repl_reading(
        "lints_repl_deny_replacing",
        Some("deny"),
        LintsFixture::REPLACE_A_CALLED_FUNCTION,
    );
    assert!(stderr.contains("error[L0803]"), "{stderr}");
    assert!(!stderr.contains("L0249"), "{stderr}");
    assert_eq!(stdout, "2\n1\n", "{stderr}");
}
