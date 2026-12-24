use std::fs;
use std::path::Path;

use knave::language::Language;

use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;

#[test]
fn a_crate_build_puts_cargo_output_in_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_shared_target").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    assert!(sandbox.shared_target().join("debug").is_dir());
    let build_directory = sandbox
        .directory
        .join("app/target")
        .join(Language::NAME)
        .join("app");
    assert!(build_directory.join("Cargo.toml").is_file());
    assert!(!build_directory.join("target").exists());
}

#[test]
fn a_user_cargo_target_dir_wins_over_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_own_target").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command.current_dir(sandbox.directory.join("app")).env(
        Sandbox::CARGO_TARGET_VARIABLE,
        sandbox.directory.join("own-target"),
    );
    Outcome::of(&mut command).assert_exit_code(0);
    assert!(sandbox.directory.join("own-target/debug").is_dir());
    assert!(!sandbox.shared_target().exists());
}

#[test]
fn projects_in_deleted_directories_leave_one_program_in_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_deleted_projects").with_fixture_tree("crates");
    for copy in ["first-copy", "second-copy", "third-copy"] {
        sandbox.build_in_a_copy_of_app(copy).assert_exit_code(0);
        sandbox.delete_directory(copy);
    }
    let programs = sandbox.programs_in_the_shared_target();
    assert_eq!(programs.len(), 1, "{programs:?}");
    assert_eq!(sandbox.built_libraries_of("answer"), 1);
}

#[test]
fn a_user_choice_of_incremental_compilation_reaches_a_path_crate() {
    let sandbox = Sandbox::admitted("crate_incremental_choice");
    let build = |copy, arguments: &[&str], choice| {
        let environment = [(Sandbox::INCREMENTAL_VARIABLE, Path::new(choice))];
        sandbox
            .build_in_a_copy_of_the_crates_with(copy, arguments, &environment)
            .assert_exit_code(0);
    };
    build("off-copy", &["build"], "0");
    assert!(sandbox.shared_names("debug/incremental").is_empty());
    build("on-copy", &["build", "--release"], "1");
    let data = sandbox.shared_names("release/incremental");
    assert_eq!(data.len(), 1, "{data:?}");
    assert!(data[0].starts_with("answer-"), "{data:?}");
}

#[test]
fn a_cargo_config_file_makes_a_release_program_incremental_while_its_project_exists() {
    Sandbox::admitted("crate_release_config")
        .with_file(".cargo/config.toml", "[build]\nincremental = true\n")
        .assert_release_data_lives_as_long_as_its_project(&[]);
}

#[test]
fn a_cargo_profile_variable_makes_a_release_program_incremental_while_its_project_exists() {
    let environment = [("CARGO_PROFILE_RELEASE_INCREMENTAL", Path::new("true"))];
    Sandbox::admitted("crate_release_variable")
        .assert_release_data_lives_as_long_as_its_project(&environment);
}

#[test]
fn an_unchanged_build_does_not_measure_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_sweep_once");
    let build = || {
        sandbox
            .build_in_a_copy_of_the_crates("copy")
            .assert_exit_code(0);
        sandbox.sweep_time()
    };
    let measured = build();
    assert_eq!(build(), measured);
}

#[test]
fn a_debug_crate_build_keeps_its_incremental_data_in_its_build_directory() {
    let sandbox = Sandbox::admitted("crate_incremental").with_fixture_tree("crates");
    sandbox.build_in_a_copy_of_app("copy").assert_exit_code(0);
    let incremental = sandbox
        .directory
        .join("copy/target")
        .join(Language::NAME)
        .join("app/incremental");
    let sessions = fs::read_dir(incremental).expect("the build is incremental");
    assert_eq!(sessions.count(), 1);
}

#[test]
fn a_user_cargo_build_dir_keeps_its_output_and_the_shared_target_stays_bounded() {
    let sandbox = Sandbox::admitted("crate_own_build_dir");
    let own_build = sandbox.directory.join("own-build");
    let old_output = Sandbox::leave_old_output(&own_build);
    for copy in ["first-copy", "second-copy", "third-copy"] {
        let environment = [("CARGO_BUILD_BUILD_DIR", own_build.as_path())];
        sandbox
            .build_in_a_copy_of_the_crates_with(copy, &["build"], &environment)
            .assert_exit_code(0);
        sandbox.delete_directory(copy);
    }
    assert!(old_output.iter().all(|path| path.exists()));
    sandbox.assert_a_user_build_dir_took_the_crates(&own_build);
}

#[test]
fn a_build_dir_in_a_cargo_config_file_reaches_cargo() {
    let sandbox = Sandbox::admitted("crate_config_build_dir").with_file(
        ".cargo/config.toml",
        "[build]\nbuild-dir = \"config-build\"\n",
    );
    sandbox
        .build_in_a_copy_of_the_crates("copy")
        .assert_exit_code(0);
    let config_build = sandbox.directory.join("config-build");
    sandbox.assert_a_user_build_dir_took_the_crates(&config_build);
}

#[test]
fn a_crate_build_removes_nothing_from_a_user_cargo_target_dir() {
    Sandbox::admitted("crate_own_target_kept")
        .assert_a_build_keeps_old_output_in(Sandbox::CARGO_TARGET_VARIABLE);
}

#[test]
fn a_crate_build_removes_nothing_from_a_user_cargo_build_target_dir() {
    Sandbox::admitted("crate_own_build_target_kept")
        .assert_a_build_keeps_old_output_in(Sandbox::CARGO_BUILD_TARGET_VARIABLE);
}

#[test]
fn a_user_cargo_build_target_dir_wins_over_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_own_build_target").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command.current_dir(sandbox.directory.join("app")).env(
        Sandbox::CARGO_BUILD_TARGET_VARIABLE,
        sandbox.directory.join("own-target"),
    );
    Outcome::of(&mut command).assert_exit_code(0);
    assert!(sandbox.directory.join("own-target/debug").is_dir());
    assert!(!sandbox.shared_target().exists());
}

#[test]
fn a_relative_cache_variable_is_ignored() {
    let sandbox = Sandbox::admitted("crate_relative_cache").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env(Sandbox::CACHE_HOME_VARIABLE, "relative-cache")
        .env("HOME", sandbox.directory.join("home"));
    Outcome::of(&mut command).assert_exit_code(0);
    let home_target = sandbox
        .directory
        .join("home/.cache")
        .join(Language::NAME)
        .join("target");
    assert!(home_target.join("debug").is_dir());
    let build_directory = sandbox
        .directory
        .join("app/target")
        .join(Language::NAME)
        .join("app");
    assert!(!build_directory.join("relative-cache").exists());
}
