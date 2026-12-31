use knave::language::Language;

use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn remove_deletes_the_entry_and_the_emptied_section() {
    let sandbox = Sandbox::admitted("remove_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "fake-json"])
        .assert_silent_success();
    sandbox
        .compiler(&["remove", "fake-json"])
        .assert_silent_success();
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn remove_of_a_crate_only_the_other_section_lists_names_that_section() {
    let sandbox = Sandbox::admitted("remove_from_other_section")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dev-dependencies (fake-json \"1.0\")))\n",
        );
    let stderr = sandbox
        .compiler(&["remove", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: the project's `dependencies` do not list `fake-json`\nhelp: `dev-dependencies` lists it: run `knave remove --dev fake-json`\n"
    );
}

#[test]
fn remove_with_dev_of_a_crate_only_dependencies_list_names_them() {
    let sandbox = Sandbox::admitted("remove_dev_from_other_section")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dependencies (fake-json \"1.0\")))\n",
        );
    let stderr = sandbox
        .compiler(&["remove", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: the project's `dev-dependencies` do not list `fake-json`\nhelp: `dependencies` lists it: run `knave remove fake-json`\n"
    );
}

#[test]
fn remove_with_dev_leaves_the_dependencies_alone() {
    let sandbox = Sandbox::admitted("remove_dev_crate").with_fake_registry();
    for arguments in [
        ["add", "fake-json"].as_slice(),
        &["add", "--dev", "fake-json"],
    ] {
        sandbox
            .compiler_with_registry(arguments)
            .assert_silent_success();
    }
    sandbox
        .compiler(&["remove", "--dev", "fake-json"])
        .assert_silent_success();
    let text = sandbox.project_file_text();
    assert!(text.contains("(dependencies (fake-json"), "{text}");
    assert!(!text.contains("dev-dependencies"), "{text}");
}

#[test]
fn remove_with_dev_of_an_unlisted_crate_names_dev_dependencies() {
    let sandbox = Sandbox::admitted("remove_dev_unlisted").with_fake_registry();
    let stderr = sandbox
        .compiler(&["remove", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: the project's `dev-dependencies` do not list `fake-json`\n"
    );
}

#[test]
fn remove_of_a_crate_the_project_does_not_list_is_a_usage_error() {
    let sandbox = Sandbox::admitted("remove_unlisted").with_fake_registry();
    let remove = sandbox.compiler(&["remove", "fake-json"]);
    assert_snapshot!(remove.assert_exit_code(2).stderr());
}

#[test]
fn remove_keeps_a_comment_before_the_entry() {
    let sandbox = Sandbox::admitted("remove_after_comment").with_fake_registry().with_file(
        &Language::project_file_name(),
        "(defproject demo\n  (dependencies ; first\n    (other \"1.0\")\n    ; json\n    (fake-json \"1.4.2\")))\n",
    );
    sandbox
        .compiler(&["remove", "fake-json"])
        .assert_silent_success();
    assert_snapshot!(sandbox.project_file_text());
}
