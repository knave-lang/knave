use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Stdio;

use knave::language::Language;

use crate::support::fake_tools::PASSTHROUGH_RUSTFMT;
use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;

const INTERRUPTED_CARGO: &str = r#"#!/bin/sh
printf '{"reason":"compiler-artifact","package_id":"path+file:///work/answer#0.1.0","target":{"name":"answer"},"filenames":["%s/debug/deps/libanswer-aaaaaaaaaaaaaaaa.rlib"],"executable":null}\n' "$CARGO_TARGET_DIR"
kill -INT $$
"#;

#[test]
fn an_interrupted_crate_build_stops_quietly_and_records_the_crates_it_finished() {
    let sandbox = Sandbox::admitted("crate_interrupted")
        .with_fixture_tree("crates")
        .with_executable("tools/cargo", INTERRUPTED_CARGO)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env("PATH", sandbox.directory.join("tools"));
    assert_eq!(Outcome::of(&mut command).assert_exit_code(130).stderr(), "");
    let records = sandbox
        .shared_target()
        .join(format!("{}-programs", Language::NAME));
    let record = fs::read_dir(records)
        .expect("the shared target holds records")
        .next()
        .expect("the build left a record")
        .expect("the sandbox lists its entries");
    let text = fs::read_to_string(record.path()).expect("the record is readable");
    assert!(text.starts_with("aaaaaaaaaaaaaaaa\n"), "{text}");
}

#[test]
fn a_crate_build_waits_while_another_command_removes_old_output() {
    let sandbox = Sandbox::admitted("crate_during_removal").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let profile = sandbox.shared_target().join("debug");
    let held = Sandbox::CARGO_LOCKS.map(|name| {
        let lock = fs::File::create(profile.join(name)).expect("the lock file opens");
        let locked = unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX) };
        assert_eq!(locked, 0);
        lock
    });
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    let mut build = command
        .current_dir(sandbox.directory.join("app"))
        .stderr(Stdio::piped())
        .spawn()
        .expect("the compiler starts");
    let mut stderr = BufReader::new(build.stderr.take().expect("the standard error is piped"));
    let mut note = String::new();
    stderr
        .read_line(&mut note)
        .expect("the standard error is readable");
    assert!(note.contains("waiting for another build in"), "{note}");
    fs::remove_dir_all(profile.join(".fingerprint")).expect("the sandbox removes directories");
    fs::remove_dir_all(profile.join("deps")).expect("the sandbox removes directories");
    drop(held);
    assert!(build.wait().expect("the build ends").success());
    assert_eq!(sandbox.programs_in_the_shared_target().len(), 1);
}

#[test]
fn a_crate_build_waiting_on_another_build_says_so() {
    let sandbox = Sandbox::admitted("crate_waiting").with_fixture_tree("crates");
    let fake_cargo = sandbox.directory.join("waiting-bin/cargo");
    fs::create_dir_all(fake_cargo.parent().expect("the fake cargo has a directory"))
        .expect("the sandbox accepts directories");
    fs::write(&fake_cargo, Sandbox::WAITING_CARGO).expect("the sandbox accepts files");
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox sets permissions");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env("PATH", sandbox.directory.join("waiting-bin"));
    let stderr = Outcome::of(&mut command).stderr();
    let shown = sandbox.masked(&stderr);
    let expected = format!(
        "note: waiting for another build in `<sandbox>/cache/{}/target`",
        Language::NAME
    );
    assert!(shown.contains(&expected), "{shown}");
}
