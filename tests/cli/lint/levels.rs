use knave::language::Language;

use crate::support::lints::lints_fixture::LintsFixture;
use crate::support::programs::UNUSED_BINDING;
use crate::support::sandbox::Sandbox;

#[test]
fn lint_fails_on_a_lint_at_its_default_deny() {
    let (code, stderr) = LintsFixture::lint(None);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0801]"), "{stderr}");
}

#[test]
fn lint_passes_on_a_warned_lint_and_prints_it() {
    let (code, stderr) = LintsFixture::lint(Some("warn"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("warning[L0801]"), "{stderr}");
}

#[test]
fn lint_passes_on_an_allowed_lint_and_prints_nothing() {
    let (code, stderr) = LintsFixture::lint(Some("allow"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("L0801"), "{stderr}");
}

#[test]
fn lint_fails_on_a_denied_lint_and_prints_it_as_an_error() {
    let (code, stderr) = LintsFixture::lint(Some("deny"));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0801]"), "{stderr}");
}

#[test]
fn lint_denying_warnings_fails_on_a_warned_lint_and_prints_it_as_an_error() {
    let (code, stderr) = LintsFixture::lint_denying_warnings(Some("warn"));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0801]"), "{stderr}");
    assert!(!stderr.contains("warning["), "{stderr}");
}

#[test]
fn lint_denying_warnings_passes_on_an_allowed_lint_and_prints_nothing() {
    let (code, stderr) = LintsFixture::lint_denying_warnings(Some("allow"));
    assert_eq!((code, stderr.as_str()), (Some(0), ""));
}

#[test]
fn lint_denying_warnings_fails_on_a_denied_lint() {
    let (code, stderr) = LintsFixture::lint_denying_warnings(Some("deny"));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0801]"), "{stderr}");
}

#[test]
fn lint_denying_warnings_fails_on_a_lint_at_its_default_deny() {
    let (code, stderr) = LintsFixture::lint_denying_warnings(None);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0801]"), "{stderr}");
}

#[test]
fn lint_fails_on_an_unreachable_arm_at_its_default_deny() {
    let (code, stderr) = LintsFixture::lint_of_an_unreachable_arm(None);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0803]"), "{stderr}");
}

#[test]
fn lint_passes_on_a_warned_unreachable_arm_and_prints_it() {
    let (code, stderr) = LintsFixture::lint_of_an_unreachable_arm(Some("warn"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
}

#[test]
fn lint_passes_on_an_allowed_unreachable_arm_and_prints_nothing() {
    let (code, stderr) = LintsFixture::lint_of_an_unreachable_arm(Some("allow"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("L0803"), "{stderr}");
}

#[test]
fn lint_fails_on_a_denied_unreachable_arm_and_prints_it_as_an_error() {
    let (code, stderr) = LintsFixture::lint_of_an_unreachable_arm(Some("deny"));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0803]"), "{stderr}");
}

#[test]
fn lint_ignores_the_lints_section_of_a_library() {
    let sandbox = Sandbox::admitted("lints_library_section")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (helping :path \"../helping\")))\n",
        )
        .with_file("app/src/main.knv", UNUSED_BINDING)
        .with_file(
            &format!("helping/{}", Language::project_file_name()),
            "(defproject helping (lints (unused-binding allow)))\n",
        )
        .with_file("helping/src/lib.knv", "(export help)\n\n(defn help () 1)\n");
    let lint = sandbox.compiler_in("app", &["lint"]);
    assert_eq!(lint.output.status.code(), Some(1), "{}", lint.stderr());
    assert!(lint.stderr().contains("error[L0801]"), "{}", lint.stderr());
}
