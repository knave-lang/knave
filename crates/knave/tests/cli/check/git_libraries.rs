use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::time::Instant;

use knave::language::Language;

use crate::support::ending_process::EndingProcess;
use crate::support::git_libraries::MISSING_COMMIT;
use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn a_fetched_git_library_needs_no_repository_again() {
    let (sandbox, _) = Sandbox::admitted("git_library_cached").with_git_library(None);
    sandbox
        .compiler_in("git-app", &["check"])
        .assert_silent_success();
    fs::remove_dir_all(sandbox.directory.join("keymap.git"))
        .expect("the sandbox removes directories");
    let run = sandbox.compiler_in("git-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "k\n");
}

#[test]
fn a_git_library_at_a_missing_commit_names_the_library() {
    let (sandbox, _) =
        Sandbox::admitted("git_library_missing_commit").with_git_library(Some(MISSING_COMMIT));
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert_snapshot!(Sandbox::without_git_messages(&stderr));
    let store = sandbox
        .directory
        .join(Sandbox::CACHE_DIRECTORY)
        .join(Language::NAME)
        .join("git");
    assert_eq!(fs::read_dir(store).expect("the store exists").count(), 0);
}

#[test]
fn a_git_library_without_git_is_an_environment_error() {
    let (sandbox, _) = Sandbox::admitted("git_library_no_git").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env("PATH", sandbox.directory.join("no-tools"));
    let check = Outcome::of(&mut command);
    let stderr = check.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot run `git` to fetch git libraries: "),
        "{stderr}"
    );
}

#[test]
fn a_git_library_without_a_cache_directory_is_an_environment_error() {
    let (sandbox, _) = Sandbox::admitted("git_library_no_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env_remove(Sandbox::CACHE_HOME_VARIABLE)
        .env_remove("HOME");
    let check = Outcome::of(&mut command);
    assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn a_git_library_falls_back_to_the_cache_under_home() {
    let (sandbox, commit) = Sandbox::admitted("git_library_home_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env_remove(Sandbox::CACHE_HOME_VARIABLE)
        .env("HOME", sandbox.directory.join("home"));
    Outcome::of(&mut command).assert_silent_success();
    let checkout = sandbox
        .directory
        .join("home/.cache")
        .join(Language::NAME)
        .join("git")
        .join(&commit);
    assert!(checkout.is_dir());
}

#[test]
fn a_git_library_with_an_unwritable_cache_is_an_environment_error() {
    let (sandbox, _) = Sandbox::admitted("git_library_unwritable_cache").with_git_library(None);
    let cache = sandbox.directory.join(Sandbox::CACHE_DIRECTORY);
    fs::create_dir_all(&cache).expect("the sandbox accepts directories");
    fs::set_permissions(
        &cache,
        fs::Permissions::from_mode(Sandbox::UNWRITABLE_DIRECTORY),
    )
    .expect("the sandbox sets permissions");
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(2).stderr();
    fs::set_permissions(&cache, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox sets permissions");
    assert!(stderr.starts_with("error: cannot write `"), "{stderr}");
}

#[test]
fn a_git_scheme_outside_the_allowed_list_is_refused() {
    let (sandbox, commit) = Sandbox::admitted("git_library_scheme").with_git_library(None);
    let project =
        format!("(defproject app (libraries (keymap :git \"ext::true\" :rev \"{commit}\")))\n");
    let sandbox = sandbox.with_file(
        &format!("git-app/{}", Language::project_file_name()),
        &project,
    );
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert!(
        stderr.starts_with("error[L0725]: cannot fetch git library `keymap`"),
        "{stderr}"
    );
    assert!(stderr.contains("not allowed"), "{stderr}");
}

#[test]
fn git_runs_with_no_prompt_the_allowed_schemes_and_batch_ssh() {
    let (sandbox, _) = Sandbox::admitted("git_library_environment").with_git_library(None);
    let stderr = sandbox
        .compiler_with_fake_git(None)
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.contains(
            "git says: fatal: prompt=0 schemes=file:git:http:https:ssh ssh=ssh -o BatchMode=yes"
        ),
        "{stderr}"
    );
}

#[test]
fn a_git_clone_that_stays_silent_stops_and_names_the_wait() {
    let (sandbox, _) = Sandbox::admitted("git_library_silent").with_git_library(None);
    let started = Instant::now();
    let check = sandbox.compiler_with_silent_git(&["check"]);
    assert!(started.elapsed() < Sandbox::INPUT_PATIENCE);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_terminated_compiler_ends_the_children_of_its_git_clone() {
    let (sandbox, _) = Sandbox::admitted("git_library_terminated").with_git_library(None);
    let (mut compiler, pid_file) = sandbox.check_with_a_lingering_git_child();
    let lingering = Sandbox::process_written_to(&pid_file);
    Sandbox::terminate(&compiler);
    let status = compiler.wait().expect("the compiler ends");
    assert_eq!(status.signal(), Some(libc::SIGTERM));
    assert!(
        EndingProcess::with_id(lingering).ends_soon(),
        "the clone's child {lingering} still runs"
    );
}

#[test]
fn a_compiler_that_ignores_hangups_fetches_through_one() {
    let (sandbox, _) = Sandbox::admitted("git_library_ignored_hangup").with_git_library(None);
    sandbox
        .check_ignoring_hangups_from_its_git()
        .assert_silent_success();
}

#[test]
fn git_keeps_the_ssh_command_the_user_set() {
    let (sandbox, _) = Sandbox::admitted("git_library_user_ssh").with_git_library(None);
    let stderr = sandbox
        .compiler_with_fake_git(Some("ssh -p 2222"))
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.contains(" ssh=ssh -p 2222"), "{stderr}");
}

#[test]
fn an_empty_cache_variable_falls_back_to_home() {
    let (sandbox, commit) = Sandbox::admitted("git_library_empty_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env(Sandbox::CACHE_HOME_VARIABLE, "")
        .env("HOME", sandbox.directory.join("home"));
    Outcome::of(&mut command).assert_silent_success();
    let checkout = sandbox
        .directory
        .join("home/.cache")
        .join(Language::NAME)
        .join("git")
        .join(commit);
    assert!(checkout.is_dir());
}

#[test]
fn a_git_library_lib_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_lib_outside")
        .with_one_git_library("lib-outside", "../lib-outside.git");
    let check = sandbox.compiler_in("git-app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_git_library_path_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_path_outside")
        .with_one_git_library("path-outside", "../path-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:path` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_relative_git_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_git_outside")
        .with_one_git_library("git-outside", "../git-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:git` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_library_inside_a_git_checkout_stays_inside_it_too() {
    let sandbox =
        Sandbox::admitted("git_library_chain").with_one_git_library("chain", "../chain.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `far` names a `:path` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_file_url_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_file_url")
        .with_one_git_library("file-url-outside", "../file-url-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:git` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_absolute_path_with_a_colon_is_local() {
    let sandbox = Sandbox::admitted("git_library_colon_path")
        .with_one_git_library("colon-path-outside", "../colon-path-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:git` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_lib_through_a_symbolic_link_outside_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_linked_lib")
        .with_one_git_library("linked-lib", "../linked-lib.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr
            .starts_with("error[L0728]: library `linked-lib` names a `:lib` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn libraries_in_one_git_checkout_may_name_each_other() {
    let sandbox = Sandbox::admitted("git_library_monorepo")
        .with_one_git_library("monorepo", "../monorepo.git")
        .with_file(
            "git-app/src/main.knv",
            "(defn main ()\n  (println \"hi\"))\n",
        );
    sandbox
        .compiler_in("git-app", &["check"])
        .assert_silent_success();
}

#[test]
fn a_git_library_lib_that_climbs_past_a_missing_directory_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_lib_climb")
        .with_one_git_library("lib-climb", "../lib-climb.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `lib-climb` names a `:lib` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_module_file_linked_outside_a_git_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_linked_module").with_fixture_tree("libraries");
    let sandbox = sandbox.with_one_git_library_from_tree("linked-module", "../linked-module.git");
    let sandbox = sandbox.with_file(
        "git-app/src/main.knv",
        "(use linked-module key)\n\n(defn main ()\n  (println key))\n",
    );
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert_snapshot!(sandbox.masked(&stderr));
}

#[test]
fn a_git_library_crate_path_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_crate_outside")
        .with_one_git_library("crate-outside", "../crate-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with(
            "error[L0728]: crate `answer` names a `:path` outside its library's checkout"
        ),
        "{stderr}"
    );
}
