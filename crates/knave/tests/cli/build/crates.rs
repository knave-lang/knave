use std::fs;
use std::path::Path;

use knave::language::Language;

use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn a_rustc_error_in_a_crate_build_maps_to_the_source() {
    let sandbox = Sandbox::admitted("crate_wrong_call").with_fixture_tree("crates");
    let build = sandbox.compiler_in("wrong-call-app", &["build"]);
    assert_snapshot!(build.assert_exit_code(1).stderr());
}

#[test]
fn a_crate_that_fails_to_build_is_named() {
    let sandbox = Sandbox::admitted("crate_broken").with_fixture_tree("crates");
    let build = sandbox.compiler_in("broken-app", &["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: crate `broken` failed to build:"),
        "{stderr}"
    );
    assert!(stderr.contains("mismatched types"), "{stderr}");
}

#[test]
fn a_crate_cargo_cannot_resolve_prints_cargo_text() {
    let sandbox = Sandbox::admitted("crate_unresolved").with_fixture_tree("crates");
    let build = sandbox.compiler_in("unresolved-app", &["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(stderr.starts_with("error: "), "{stderr}");
    assert!(stderr.contains("Cargo.toml"), "{stderr}");
}

#[test]
fn a_crate_build_without_cargo_is_an_environment_error() {
    let sandbox = Sandbox::admitted("crate_no_cargo").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env("PATH", sandbox.directory.join("no-tools"));
    let stderr = Outcome::of(&mut command).assert_exit_code(2).stderr();
    assert!(
        stderr
            .contains("error: cannot run cargo, which builds a project with crate dependencies: "),
        "{stderr}"
    );
}

#[test]
fn an_unchanged_program_keeps_its_generated_source_file() {
    let sandbox = Sandbox::admitted("crate_unchanged_source").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let source = sandbox.directory.join("app/target/knave/app/src/main.rs");
    let first = fs::metadata(&source)
        .and_then(|metadata| metadata.modified())
        .expect("the source exists");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let second = fs::metadata(&source)
        .and_then(|metadata| metadata.modified())
        .expect("the source exists");
    assert_eq!(first, second);
}

#[test]
fn a_missing_crate_path_resolves_from_the_project_root() {
    let sandbox = Sandbox::admitted("crate_missing_path")
        .with_fixture_tree("crates")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (dependencies (answer :path \"../nowhere\")))\n",
        );
    let stderr = sandbox
        .compiler_in("app", &["build"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        sandbox
            .masked(&stderr)
            .contains("<sandbox>/nowhere/Cargo.toml"),
        "{stderr}"
    );
}

#[test]
fn a_dependency_named_like_the_program_package_is_still_a_dependency() {
    let sandbox = Sandbox::admitted("crate_program_like_name").with_fixture_tree("crates");
    Sandbox::copy_tree(
        &sandbox.directory.join("broken"),
        &sandbox.directory.join("knave-program-broken"),
    );
    let sandbox = sandbox.with_file(
        &format!("broken-app/{}", Language::project_file_name()),
        "(defproject app (dependencies (broken :path \"../knave-program-broken\")))\n",
    );
    let stderr = sandbox
        .compiler_in("broken-app", &["build"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        stderr.starts_with("error: crate `broken` failed to build:"),
        "{stderr}"
    );
}

#[test]
fn a_build_uses_the_project_cargo_lock() {
    let sandbox = Sandbox::admitted("crate_lock_in").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let lock = sandbox.directory.join("app/Cargo.lock");
    let written = fs::read_to_string(&lock).expect("the build writes a lock file");
    let older = written.replacen("version = 4", "version = 3", 1);
    fs::write(&lock, &older).expect("the sandbox accepts files");
    let entry = sandbox.directory.join("app/src/main.knv");
    let source = fs::read_to_string(&entry).expect("the entry is readable");
    fs::write(&entry, format!("{source}\n")).expect("the sandbox accepts files");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let kept = fs::read_to_string(&lock).expect("the lock file stays");
    assert!(kept.contains("version = 3"), "{kept}");
}
