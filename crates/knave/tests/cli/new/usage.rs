use std::fs;
use std::os::unix::fs::PermissionsExt;
#[cfg(target_os = "linux")]
use std::path::Path;

#[cfg(target_os = "linux")]
use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn new_refuses_a_directory_that_exists() {
    let sandbox = Sandbox::admitted("new_existing").with_file("demo-app/notes.txt", "kept\n");
    let new = sandbox.compiler(&["new", "demo-app"]);
    assert_snapshot!(new.assert_exit_code(2).stderr());
}

#[test]
fn new_rejects_a_name_that_is_not_kebab_case() {
    let sandbox = Sandbox::admitted("new_bad_name");
    let new = sandbox.compiler(&["new", "DemoApp"]);
    assert_snapshot!(new.assert_exit_code(1).stderr());
}

#[test]
fn new_labels_each_rejected_name_on_the_argument() {
    let sandbox = Sandbox::admitted("new_rejected_names");
    let rejected = [
        ("digit_first", "1abc"),
        ("spaced", "a b"),
        ("entry_injection", "x :entry \"../outside/escaped\""),
    ];
    for (label, name) in rejected {
        let new = sandbox.compiler(&["new", name]);
        assert_snapshot!(
            format!("new_rejects_{label}"),
            new.assert_exit_code(1).stderr()
        );
    }
    assert_eq!(
        fs::read_dir(&sandbox.directory)
            .expect("the sandbox is readable")
            .count(),
        0
    );
}

#[test]
fn new_reports_a_directory_it_cannot_write() {
    let sandbox = Sandbox::admitted("new_unwritable");
    fs::set_permissions(
        &sandbox.directory,
        fs::Permissions::from_mode(Sandbox::UNWRITABLE_DIRECTORY),
    )
    .expect("the sandbox sets permissions");
    let new = sandbox.compiler(&["new", "demo"]);
    let stderr = new.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot write `demo/project.knv`: "),
        "{stderr}"
    );
}

#[test]
fn new_rejects_an_empty_name_as_a_usage_error() {
    let sandbox = Sandbox::admitted("new_empty_name");
    let new = sandbox.compiler(&["new", ""]);
    assert_snapshot!(new.assert_exit_code(2).stderr());
}

#[cfg(target_os = "linux")]
#[test]
fn new_removes_its_directory_after_a_failed_write() {
    let sandbox = Sandbox::admitted("new_failed_write");
    let new = Outcome::of(&mut sandbox.command(
        Path::new("sh"),
        &[
            "-c",
            "trap '' XFSZ; ulimit -f 0; exec \"$0\" new demo",
            Sandbox::COMPILER,
        ],
    ));
    let stderr = new.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot write `demo/project.knv`: "),
        "{stderr}"
    );
    assert!(!sandbox.directory.join("demo").exists());
}
