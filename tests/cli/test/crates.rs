use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use knave::language::Language;

use crate::support::sandbox::Sandbox;

#[test]
fn a_second_test_run_through_cargo_rewrites_and_relinks_nothing() {
    let sandbox = Sandbox::admitted("crate_test_unchanged").with_fixture_tree("crates");
    let built = || {
        sandbox
            .compiler_in("dev-only-app", &["test"])
            .assert_exit_code(0);
        let deps = sandbox.shared_target().join("debug/deps");
        let binary = fs::read_dir(&deps)
            .expect("the shared target holds the built crates")
            .map(|entry| entry.expect("the target lists its files").path())
            .find(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("dev_only_app_tests_") && path.extension().is_none()
            })
            .expect("the test target is built");
        let source = sandbox
            .directory
            .join("dev-only-app/target/knave/dev-only-app/test_runner/src/main.rs");
        [binary, source].map(|path| {
            fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .expect("the built files have a time")
        })
    };
    let first = built();
    assert_eq!(built(), first);
}

#[test]
fn two_test_runs_of_one_project_at_once_both_pass() {
    let sandbox = Sandbox::admitted("crate_test_together").with_fixture_tree("crates");
    let runs: Vec<Child> = (0..2)
        .map(|_| {
            sandbox
                .command(Path::new(Sandbox::COMPILER), &["test"])
                .current_dir(sandbox.directory.join("dev-only-app"))
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("the compiler starts")
        })
        .collect();
    for run in runs {
        let output = run.wait_with_output().expect("the run ends");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}");
        assert!(
            stdout.contains("test checks/reads-the-dev-crate ... ok"),
            "{stdout}"
        );
    }
}

#[test]
fn a_test_run_waits_while_another_run_builds_the_same_crate() {
    let sandbox = Sandbox::admitted("crate_test_waiting").with_fixture_tree("crates");
    let crate_directory = sandbox.directory.join(format!(
        "dev-only-app/target/{}/dev-only-app/test_runner",
        Language::NAME
    ));
    fs::create_dir_all(&crate_directory).expect("the sandbox accepts directories");
    let held = fs::File::create(crate_directory.join("build.lock")).expect("the lock file opens");
    let locked = unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&held), libc::LOCK_EX) };
    assert_eq!(locked, 0);
    let mut run = sandbox
        .command(Path::new(Sandbox::COMPILER), &["test"])
        .current_dir(sandbox.directory.join("dev-only-app"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the compiler starts");
    let mut first_line = String::new();
    BufReader::new(run.stderr.take().expect("standard error is piped"))
        .read_line(&mut first_line)
        .expect("standard error is readable");
    drop(held);
    let output = run.wait_with_output().expect("the run ends");
    assert!(
        first_line.starts_with("note: waiting for another build in `"),
        "{first_line}"
    );
    assert!(output.status.success());
}

#[test]
fn a_test_run_holds_its_crate_lock_while_cargo_builds() {
    let sandbox = Sandbox::admitted("crate_test_lock_held").with_fixture_tree("crates");
    let release = sandbox.directory.join("release-cargo");
    let fifo = std::ffi::CString::new(release.as_os_str().as_encoded_bytes())
        .expect("the sandbox path has no zero byte");
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let blocked_cargo = format!("#!/bin/sh\n: < '{}'\nexit 101\n", release.display());
    let fake_cargo = sandbox.directory.join("blocked-bin/cargo");
    fs::create_dir_all(fake_cargo.parent().expect("the fake cargo has a directory"))
        .expect("the sandbox accepts directories");
    fs::write(&fake_cargo, blocked_cargo).expect("the sandbox accepts files");
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox sets permissions");
    let mut run = sandbox
        .command(Path::new(Sandbox::COMPILER), &["test"])
        .current_dir(sandbox.directory.join("dev-only-app"))
        .env("PATH", sandbox.directory.join("blocked-bin"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the compiler starts");
    let crate_directory = sandbox.directory.join(format!(
        "dev-only-app/target/{}/dev-only-app/test_runner",
        Language::NAME
    ));
    let started = Instant::now();
    while !crate_directory.join("src/main.rs").is_file() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the crate is written"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let lock = fs::File::open(crate_directory.join("build.lock")).expect("the lock file exists");
    let taken = unsafe {
        libc::flock(
            std::os::fd::AsRawFd::as_raw_fd(&lock),
            libc::LOCK_EX | libc::LOCK_NB,
        )
    };
    fs::write(&release, "").expect("the fake cargo is released");
    run.wait().expect("the run ends");
    assert_eq!(taken, -1, "the run holds its lock while cargo builds");
}

#[test]
fn a_test_program_does_not_pass_its_marker_to_child_processes() {
    let sandbox = Sandbox::admitted("test_marker_hidden").with_file(
        "hidden.knv",
        "(use prelude/test assert deftest)\n\n(def marker-hidden\n  (rust \"std::env::var(\\\"KNAVE_TEST_MARKER\\\").is_err()\" (fn () bool)))\n\n(deftest hides-the-marker\n  (assert (marker-hidden)))\n",
    );
    let stdout = sandbox
        .compiler(&["test", "hidden.knv"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test hidden/hides-the-marker ... ok"),
        "{stdout}"
    );
}

#[test]
fn test_builds_through_cargo_with_only_dev_crates() {
    let sandbox = Sandbox::admitted("crate_dev_only_test").with_fixture_tree("crates");
    let stdout = sandbox
        .compiler_in("dev-only-app", &["test"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test checks/reads-the-dev-crate ... ok"),
        "{stdout}"
    );
}

#[test]
fn test_builds_through_cargo_with_only_the_project_crates() {
    let sandbox = Sandbox::admitted("crate_test_without_dev").with_fixture_tree("crates");
    let stdout = sandbox
        .compiler_in("app", &["test"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test answers/reads-the-crate ... ok"),
        "{stdout}"
    );
}

#[test]
fn test_builds_through_cargo_with_the_crates_and_dev_crates() {
    let sandbox = Sandbox::admitted("crate_test").with_fixture_tree("crates");
    let stdout = sandbox
        .compiler_in("tested-app", &["test"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test checks/matches-the-expected-value ... ok"),
        "{stdout}"
    );
    assert!(
        sandbox
            .directory
            .join("tested-app/target/knave/tested-app/test_runner/Cargo.toml")
            .is_file()
    );
}
