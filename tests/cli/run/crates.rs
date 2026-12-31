use std::fs;

use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn run_builds_a_program_with_a_path_crate_through_cargo() {
    let sandbox = Sandbox::admitted("crate_run").with_fixture_tree("crates");
    let run = sandbox.compiler_in("app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "42\n");
    assert!(sandbox.directory.join("app/Cargo.lock").is_file());
}

#[test]
fn a_crate_function_that_copies_its_closure_gets_one_that_borrows_text() {
    let sandbox = Sandbox::admitted("crate_copied_closure").with_fixture_tree("crates");
    let run = sandbox.compiler_in("copying-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "6\n");
}

#[test]
fn a_program_behaves_the_same_built_by_rustc_and_by_cargo() {
    let sandbox = Sandbox::admitted("crate_compare").with_fixture_tree("crates");
    for scenario in ["overflow", "zero", "leave"] {
        for profile in [None, Some("--release")] {
            let direct = sandbox.compared_run(scenario, profile, false);
            let through_cargo = sandbox.compared_run(scenario, profile, true);
            assert_eq!(direct, through_cargo, "{scenario} {profile:?}");
        }
    }
}

#[test]
fn a_library_crate_joins_the_program_manifest() {
    let sandbox = Sandbox::admitted("crate_from_library").with_fixture_tree("crates");
    let run = sandbox.compiler_in("library-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "42\n");
    let manifest = fs::read_to_string(
        sandbox
            .directory
            .join("library-app/target/knave/app/Cargo.toml"),
    )
    .expect("the build writes a manifest");
    let shown: Vec<String> = sandbox
        .masked(&manifest)
        .lines()
        .map(|line| match line.strip_prefix(Sandbox::BIN_NAME_PREFIX) {
            Some(_) => format!("{}<hash>\"", Sandbox::BIN_NAME_PREFIX),
            None => line.to_string(),
        })
        .collect();
    assert_snapshot!(shown.join("\n"));
}

#[test]
fn run_of_another_file_in_a_project_with_crates_builds_through_cargo() {
    let sandbox = Sandbox::admitted("crate_other_file").with_fixture_tree("crates");
    let run = sandbox.compiler_in("app", &["run", "src/tools/next.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "43\n");
}

#[test]
fn run_of_a_loose_file_in_a_project_with_crates_never_runs_another_file_program() {
    let sandbox = Sandbox::with_loose_crate_programs("crate_loose_stale");
    let run = |file| sandbox.compiler_in("app/scratch", &["run", file]);
    run("answer.knv").assert_exit_code(0);
    run("next.knv").assert_exit_code(0);
    assert_eq!(run("answer.knv").assert_exit_code(0).stdout(), "42\n");
}

#[test]
fn run_of_a_loose_file_that_fails_in_rustc_after_another_build_reports_the_error() {
    let sandbox = Sandbox::with_loose_crate_programs("crate_loose_failed");
    let run = |file| sandbox.compiler_in("app/scratch", &["run", file]);
    run("dangling.knv").assert_exit_code(1);
    run("answer.knv").assert_exit_code(0);
    let rerun = run("dangling.knv");
    assert_eq!(rerun.stdout(), "");
    let stderr = rerun.assert_exit_code(1).stderr();
    assert!(stderr.starts_with("error[E0515]"), "{stderr}");
}

#[test]
fn two_copies_of_a_project_with_crates_each_run_their_own_program() {
    let sandbox = Sandbox::admitted("crate_project_copies").with_fixture_tree("crates");
    Sandbox::copy_tree(
        &sandbox.directory.join("app"),
        &sandbox.directory.join("app-copy"),
    );
    let sandbox = sandbox.with_file(
        "app-copy/src/main.knv",
        "(def answer\n  (rust \"answer::answer()\" (fn () i64)))\n\n\
         (defn main () (println (+ (answer) 1000)))\n",
    );
    let run = |project| sandbox.compiler_in(project, &["run"]);
    run("app").assert_exit_code(0);
    run("app-copy").assert_exit_code(0);
    assert_eq!(run("app").assert_exit_code(0).stdout(), "42\n");
}

#[test]
fn loose_files_in_a_project_with_crates_share_the_built_crates() {
    let sandbox = Sandbox::with_loose_crate_programs("crate_loose_shared");
    for file in ["answer.knv", "next.knv"] {
        sandbox
            .compiler_in("app/scratch", &["run", file])
            .assert_exit_code(0);
    }
    assert_eq!(sandbox.built_libraries_of("answer"), 1);
}

#[test]
fn a_trait_method_never_runs_a_method_of_a_crate_with_its_new_name() {
    let sandbox = Sandbox::admitted("crate_method_names").with_fixture_tree("crates");
    for (file, printed) in [
        ("src/main.knv", "7\n8\n"),
        ("src/bounds.knv", "7\n8\n9\n"),
        ("src/scope.knv", "17\n"),
        ("src/template.knv", "8\n"),
        ("src/guard.knv", "7\n"),
        ("src/import.knv", "8\n"),
        ("src/binder.knv", "7\n"),
        ("src/escape.knv", "8\n"),
    ] {
        let run = sandbox.compiler_in("finder-app", &["run", file]);
        assert_eq!(run.assert_exit_code(0).stdout(), printed, "{file}");
    }
}
