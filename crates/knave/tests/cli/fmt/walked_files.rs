use knave::language::Language;

use super::{FORMATTED, UNFORMATTED, UNLAID_PROJECT};
use crate::support::projects::PROJECT;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn fmt_formats_every_source_file_under_a_directory() {
    let sandbox = Sandbox::admitted("fmt_directory")
        .with_file("project/twice.knv", UNFORMATTED)
        .with_file("project/nested/limit.knv", UNFORMATTED)
        .with_file("project/notes.txt", UNFORMATTED);
    sandbox
        .compiler(&["fmt", "project"])
        .assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("project/twice.knv"),
            sandbox.contents("project/nested/limit.knv"),
            sandbox.contents("project/notes.txt"),
        ],
        [FORMATTED, FORMATTED, UNFORMATTED].map(String::from)
    );
}

#[test]
fn fmt_skips_a_symlinked_directory() {
    let sandbox = Sandbox::admitted("fmt_symlinked_directory")
        .with_file("project/twice.knv", UNFORMATTED)
        .with_file("elsewhere/limit.knv", UNFORMATTED);
    std::os::unix::fs::symlink(
        sandbox.directory.join("elsewhere"),
        sandbox.directory.join("project/linked"),
    )
    .expect("the sandbox accepts a symlink");
    sandbox
        .compiler(&["fmt", "project"])
        .assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("project/twice.knv"),
            sandbox.contents("elsewhere/limit.knv"),
        ],
        [FORMATTED, UNFORMATTED].map(String::from)
    );
}

#[test]
fn fmt_skips_hidden_directories_and_the_project_build_directory() {
    let sandbox = Sandbox::admitted("fmt_skipped_directories")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("twice.knv", UNFORMATTED)
        .with_file(".direnv/limit.knv", UNFORMATTED)
        .with_file("target/limit.knv", UNFORMATTED)
        .with_file("src/target/limit.knv", UNFORMATTED)
        .with_file("tests/target/limit.knv", UNFORMATTED);
    sandbox.compiler(&["fmt", "."]).assert_silent_success();
    assert_eq!(
        [
            "twice.knv",
            ".direnv/limit.knv",
            "target/limit.knv",
            "src/target/limit.knv",
            "tests/target/limit.knv",
        ]
        .map(|file| sandbox.contents(file)),
        [FORMATTED, UNFORMATTED, UNFORMATTED, FORMATTED, FORMATTED].map(String::from)
    );
}

#[test]
fn fmt_in_a_project_walks_a_target_directory_below_the_root() {
    let sandbox = Sandbox::admitted("fmt_project_inner_target")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/target/limit.knv", UNFORMATTED);
    sandbox.compiler(&["fmt", "src"]).assert_silent_success();
    assert_eq!(sandbox.contents("src/target/limit.knv"), FORMATTED);
}

#[test]
fn fmt_outside_a_project_skips_only_the_target_directory_of_its_walk() {
    let sandbox = Sandbox::admitted("fmt_skipped_walk_target")
        .with_file("loose/target/limit.knv", UNFORMATTED)
        .with_file("loose/src/target/limit.knv", UNFORMATTED);
    sandbox.compiler(&["fmt", "loose"]).assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("loose/target/limit.knv"),
            sandbox.contents("loose/src/target/limit.knv"),
        ],
        [UNFORMATTED, FORMATTED].map(String::from)
    );
}

#[test]
fn fmt_check_without_a_path_prints_paths_relative_to_the_working_directory() {
    let sandbox = Sandbox::admitted("fmt_project_check_paths")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/twice.knv", UNFORMATTED);
    let from_root = sandbox.compiler(&["fmt", "--check"]);
    let from_source = sandbox.compiler_in("src", &["fmt", "--check"]);
    assert_eq!(
        [
            from_root.assert_exit_code(1).stdout(),
            from_source.assert_exit_code(1).stdout()
        ],
        ["src/twice.knv\n", "../src/twice.knv\n"]
    );
}

#[test]
fn fmt_without_a_path_lays_out_the_whole_project_from_a_subdirectory() {
    let sandbox = Sandbox::admitted("fmt_project_default")
        .with_file(
            &format!("browser/{}", Language::project_file_name()),
            UNLAID_PROJECT,
        )
        .with_file(
            &format!("hints/{}", Language::project_file_name()),
            "(defproject hints)\n",
        )
        .with_file("hints/src/lib.knv", "(def hint 1)\n")
        .with_file("browser/src/twice.knv", UNFORMATTED)
        .with_file("browser/src/.direnv/limit.knv", UNFORMATTED);
    sandbox
        .compiler_in("browser/src", &["fmt"])
        .assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("browser/src/twice.knv"),
            sandbox.contents("browser/src/.direnv/limit.knv"),
        ],
        [FORMATTED, UNFORMATTED].map(String::from)
    );
    assert_snapshot!(sandbox.contents(&format!("browser/{}", Language::project_file_name())));
}
