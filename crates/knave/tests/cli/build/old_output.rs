use std::path::PathBuf;
use std::{fs, thread};

use knave::language::Language;

use crate::support::sandbox::Sandbox;

#[test]
fn path_crates_in_deleted_directories_leave_the_incremental_data_of_one_build() {
    let sandbox = Sandbox::admitted("crate_deleted_path_crates");
    for copy in ["first-copy", "second-copy", "third-copy"] {
        sandbox
            .build_in_a_copy_of_the_crates(copy)
            .assert_exit_code(0);
        sandbox.delete_directory(copy);
    }
    let data = sandbox.shared_names("debug/incremental");
    assert_eq!(data.len(), 1, "{data:?}");
    assert!(data[0].starts_with("answer-"), "{data:?}");
}

#[test]
fn an_unchanged_build_keeps_the_crates_of_a_program_that_passes_the_limit_alone() {
    let sandbox = Sandbox::admitted("crate_alone_past_limit");
    let build = || {
        sandbox
            .build_in_a_copy_of_the_crates("only-copy")
            .assert_exit_code(0);
    };
    build();
    sandbox.grow_the_program_of_newest_build(11_000_000_000);
    let built = sandbox.built_crate_files();
    build();
    assert_eq!(sandbox.built_crate_files(), built);
}

#[test]
fn an_unchanged_build_of_the_older_of_two_programs_past_the_limit_keeps_its_crates() {
    let sandbox = Sandbox::admitted("crate_older_past_limit");
    let build = |copy| {
        sandbox
            .build_in_a_copy_of_the_crates(copy)
            .assert_exit_code(0);
        sandbox.grow_the_program_of_newest_build(6_000_000_000);
    };
    build("older-copy");
    let built = sandbox.built_crate_files();
    build("newer-copy");
    sandbox
        .build_in_a_copy_of_the_crates("older-copy")
        .assert_exit_code(0);
    let left = sandbox.built_crate_files();
    assert!(built.iter().all(|file| left.contains(file)), "{left:?}");
}

#[test]
fn a_crate_build_removes_the_output_that_an_earlier_version_left() {
    let sandbox = Sandbox::admitted("crate_earlier_output").with_fixture_tree("crates");
    let old_output = Sandbox::leave_old_output(&sandbox.shared_target());
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let left: Vec<&PathBuf> = old_output.iter().filter(|path| path.exists()).collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_crate_build_removes_old_output_even_when_it_cannot_write_its_record() {
    let sandbox = Sandbox::admitted("crate_full_disk").with_fixture_tree("crates");
    let old_output = Sandbox::leave_old_output(&sandbox.shared_target());
    let records = sandbox
        .shared_target()
        .join(format!("{}-programs", Language::NAME));
    fs::write(records, "").expect("the sandbox accepts files");
    let build = sandbox.compiler_in("app", &["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot record what the build uses in the shared target"),
        "{stderr}"
    );
    assert!(old_output.iter().all(|path| !path.exists()));
}

#[test]
fn an_old_dependency_with_a_build_script_stays_while_a_project_uses_it() {
    Sandbox::admitted("crate_old_build_script")
        .with_fixture_tree("crates")
        .with_file("answer/build.rs", "fn main() {}\n")
        .assert_an_old_dependency_stays();
}

#[test]
fn an_old_dependency_whose_files_have_no_hash_stays_while_a_project_uses_it() {
    let sandbox = Sandbox::admitted("crate_old_cdylib").with_fixture_tree("crates");
    let manifest = sandbox.written_file("answer/Cargo.toml");
    sandbox
        .with_file(
            "answer/Cargo.toml",
            &manifest.replace("[lib]\n", "[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n"),
        )
        .assert_an_old_dependency_stays();
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_cdylib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(Sandbox::ONLY_A_C_LIBRARY);
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_cdylib_and_an_rlib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(r#"["cdylib", "rlib"]"#);
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_dylib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(r#"["dylib"]"#);
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_staticlib_and_an_rlib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(r#"["staticlib", "rlib"]"#);
}

#[test]
fn two_live_projects_keep_the_data_of_their_own_copy_of_a_crate_without_a_hash() {
    let sandbox = Sandbox::admitted("crate_two_live");
    let copies = ["first-copy", "second-copy"];
    for copy in copies {
        sandbox.copy_the_crates_as(copy, r#"["cdylib", "rlib"]"#);
        sandbox.build_a_copy_with(copy, &["build"]);
    }
    let used = sandbox.crate_data_and_units("debug");
    assert_eq!(used.each_ref().map(Vec::len), [2, 2], "{used:?}");
    for copy in copies {
        Sandbox::age(&sandbox.shared_target(), 1);
        sandbox.build_a_copy_with(copy, &["build"]);
        assert_eq!(sandbox.crate_data_and_units("debug"), used);
    }
}

#[test]
fn a_build_that_waits_records_only_its_own_copy_of_a_crate() {
    Sandbox::admitted("crate_waits")
        .assert_a_build_that_waits_records_only_its_own_output(r#"["rlib"]"#);
}

#[test]
fn a_build_that_waits_records_only_its_own_copy_of_a_crate_without_a_hash() {
    Sandbox::admitted("crate_waits_unhashed")
        .assert_a_build_that_waits_records_only_its_own_output(r#"["cdylib", "rlib"]"#);
}

#[test]
fn a_build_that_passes_the_limit_removes_the_other_profile_of_its_project() {
    let sandbox = Sandbox::admitted("crate_other_profile");
    sandbox
        .build_in_a_copy_of_the_crates_with("copy", &["build", "--release"], &[])
        .assert_exit_code(0);
    let program = sandbox.shared_directory_named(
        "release/.fingerprint",
        &format!("{}-program-", Language::NAME),
    );
    let release_bytes = Sandbox::bytes_of(&sandbox.shared_target());
    let bytes_left = 100_000;
    fs::File::create(program.join("large-output"))
        .and_then(|file| file.set_len(10_000_000_000 - release_bytes - bytes_left))
        .expect("the sandbox accepts files");
    sandbox
        .build_in_a_copy_of_the_crates("copy")
        .assert_exit_code(0);
    assert!(!program.exists());
}

#[test]
fn crate_builds_at_once_succeed_while_each_removes_old_output() {
    let sandbox = Sandbox::admitted("crate_builds_at_once").with_fixture_tree("crates");
    Sandbox::leave_old_output(&sandbox.shared_target());
    thread::scope(|scope| {
        for copy in ["first-copy", "second-copy", "third-copy", "fourth-copy"] {
            let sandbox = &sandbox;
            scope.spawn(move || {
                sandbox.build_in_a_copy_of_app(copy).assert_exit_code(0);
                sandbox.build_in_a_copy_of_app(copy).assert_exit_code(0);
                sandbox.delete_directory(copy);
            });
        }
    });
}
