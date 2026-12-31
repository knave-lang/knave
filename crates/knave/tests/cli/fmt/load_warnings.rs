use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Instant;

use knave::language::Language;

use super::{FORMATTED, LOOP_CALL, LOOP_CALL_SHAPED};
use crate::support::git_libraries::MISSING_COMMIT;
use crate::support::outcome::Outcome;
use crate::support::programs::LOOP_SHAPE;
use crate::support::projects::{PROJECT, PROJECT_WITH_UNKNOWN_KEY};
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const LOOP_CALL_AS_CALL: &str = "(use shapes/loops dotimes)\n\n(dotimes (index 10)\n         (println \"first line of the body\")\n         (println index))\n";
const UNREACHABLE_REPOSITORY: &str = "http://10.255.255.1/grid.git";

#[test]
fn fmt_warns_once_and_lays_out_by_the_directory_search_when_a_git_library_cannot_be_fetched() {
    let project = format!(
        "(defproject app (libraries (grid :git \"../missing.git\" :rev \"{MISSING_COMMIT}\")))\n"
    );
    let sandbox = Sandbox::admitted("fmt_git_unfetchable")
        .with_file(&Language::project_file_name(), &project)
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("src/main.knv", LOOP_CALL)
        .with_file("src/other.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv", "src/other.knv"]);
    let stderr = fmt.assert_exit_code(0).stderr();
    assert_snapshot!(Sandbox::without_git_messages(&stderr));
    assert_eq!(sandbox.contents("src/main.knv"), LOOP_CALL_SHAPED);
    assert_eq!(sandbox.contents("src/other.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_with_a_git_library_at_an_unreachable_host_finishes_at_once() {
    let project = format!(
        "(defproject app (libraries (grid :git \"{UNREACHABLE_REPOSITORY}\" :rev \"{MISSING_COMMIT}\")))\n"
    );
    let sandbox = Sandbox::admitted("fmt_git_unreachable")
        .with_file(&Language::project_file_name(), &project)
        .with_file("src/main.knv", LOOP_CALL);
    let started = Instant::now();
    let fmt = sandbox.compiler(&["fmt", "src/main.knv"]);
    assert!(started.elapsed() < Sandbox::INPUT_PATIENCE);
    assert!(fmt.assert_exit_code(0).stderr().starts_with("warning: "));
}

#[test]
fn fmt_in_a_project_warns_of_a_module_that_the_compiler_cannot_reach() {
    let sandbox = Sandbox::admitted("fmt_project_parent_shapes")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("shapes/loops.knv", LOOP_SHAPE)
        .with_file("scripts/loops.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "scripts/loops.knv"]);
    fmt.assert_exit_code(0);
    assert!(fmt.stderr().contains("warning[L0263]"), "{}", fmt.stderr());
    assert_eq!(sandbox.contents("scripts/loops.knv"), LOOP_CALL_AS_CALL);
}

#[test]
fn fmt_in_a_project_whose_libraries_cannot_load_warns_and_lays_out_by_the_directory_search() {
    let sandbox = Sandbox::admitted("fmt_unloadable_project")
        .with_file(
            &Language::project_file_name(),
            "(defproject app (libraries (missing :path \"../missing\")))\n",
        )
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("src/main.knv", LOOP_CALL)
        .with_file("src/other.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv", "src/other.knv"]);
    assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
    assert_eq!(sandbox.contents("src/main.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_warns_once_of_a_module_that_two_files_use_and_lays_out_its_macros_as_calls() {
    let sandbox = Sandbox::admitted("fmt_missing_shape_module")
        .with_file("main.knv", LOOP_CALL)
        .with_file("other.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "main.knv", "other.knv"]);
    assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
    assert_eq!(
        (sandbox.contents("main.knv"), sandbox.contents("other.knv")),
        (LOOP_CALL_AS_CALL.to_string(), LOOP_CALL_AS_CALL.to_string())
    );
}

#[test]
fn fmt_warns_of_a_missing_module_once_for_each_directory_that_searches_for_it() {
    let sandbox = Sandbox::admitted("fmt_missing_shape_module_two_directories")
        .with_file("first/main.knv", LOOP_CALL)
        .with_file("second/main.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "first/main.knv", "second/main.knv"]);
    assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
}

#[test]
fn fmt_warns_once_of_a_module_that_a_source_file_and_a_test_file_use() {
    let sandbox = Sandbox::admitted("fmt_missing_shape_module_source_and_test")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/main.knv", LOOP_CALL)
        .with_file("tests/loops.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv", "tests/loops.knv"]);
    assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
}

#[test]
fn fmt_prints_an_unknown_project_key_as_a_warning() {
    let sandbox = Sandbox::admitted("fmt_unknown_project_key_warning")
        .with_file(&Language::project_file_name(), PROJECT_WITH_UNKNOWN_KEY)
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv"]);
    let stderr = fmt.assert_exit_code(0).stderr();
    assert!(stderr.contains("warning[L0704]"), "{stderr}");
    assert!(!stderr.contains("error["), "{stderr}");
}

#[test]
fn fmt_reports_an_unclosed_project_file_it_formats_once() {
    let sandbox = Sandbox::admitted("fmt_unclosed_project_file_once")
        .with_file(&Language::project_file_name(), "(defproject app\n")
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches("this list is never closed").count(),
        1,
        "{stderr}"
    );
    assert!(!stderr.ends_with("\n\n"), "{stderr}");
    assert_snapshot!(sandbox.masked(&fmt.transcript()));
}

#[test]
fn fmt_reports_why_a_project_does_not_load_before_the_load_warning() {
    let sandbox = Sandbox::admitted("fmt_project_reason_first")
        .with_file(&Language::project_file_name(), "(defproject app\n")
        .with_file("app.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "--check", "."]);
    let stderr = fmt.assert_exit_code(1).stderr();
    let reason = stderr
        .find("this list is never closed")
        .expect("the reason prints");
    let warning = stderr
        .find("cannot load the project")
        .expect("the warning prints");
    assert!(reason < warning, "{stderr}");
}

#[test]
fn fmt_warns_once_of_an_unreadable_project_file_it_formats_and_exits_0() {
    let sandbox =
        Sandbox::admitted("fmt_unreadable_project_file_once").with_file("src/main.knv", FORMATTED);
    fs::write(
        sandbox.directory.join(Language::project_file_name()),
        b"(defproject app)\n\xff\n",
    )
    .expect("the sandbox accepts a project file");
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(0).stderr();
    let unreadable = format!("warning: cannot read `./{}`", Language::project_file_name());
    assert_eq!(stderr.matches("cannot read").count(), 1, "{stderr}");
    assert!(
        stderr.lines().any(|line| line.starts_with(&unreadable)),
        "{stderr}"
    );
    assert!(!stderr.contains("error:"), "{stderr}");
}

#[test]
fn fmt_reports_an_unclosed_library_project_file_it_formats_once() {
    let sandbox = Sandbox::admitted("fmt_unclosed_library_project_file_once")
        .with_file(
            &Language::project_file_name(),
            "(defproject app (libraries (shapes :path \"shapes\")))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes\n",
        )
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches("this list is never closed").count(),
        1,
        "{stderr}"
    );
}

#[test]
fn fmt_of_a_project_file_that_reads_keeps_its_load_warning() {
    let sandbox = Sandbox::admitted("fmt_formatted_project_file_load_warning")
        .with_file(&Language::project_file_name(), PROJECT_WITH_UNKNOWN_KEY)
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(0).stderr();
    assert_eq!(stderr.matches("warning[L0704]").count(), 1, "{stderr}");
}

#[test]
fn fmt_with_an_unreadable_project_file_warns_that_it_cannot_read_it() {
    let sandbox = Sandbox::admitted("fmt_unreadable_project")
        .with_file(&Language::project_file_name(), "(defproject app)\n")
        .with_file("src/main.knv", LOOP_CALL);
    let project_file = sandbox.directory.join(Language::project_file_name());
    fs::set_permissions(
        &project_file,
        fs::Permissions::from_mode(Sandbox::NO_ACCESS),
    )
    .expect("the sandbox changes permissions");
    let fmt = sandbox.compiler(&["fmt", "src/main.knv"]);
    assert_snapshot!(fmt.assert_exit_code(0).stderr());
}

#[test]
fn fmt_without_a_cache_directory_warns_that_git_libraries_have_no_cache() {
    let (sandbox, _) = Sandbox::admitted("fmt_git_no_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["fmt", "src/main.knv"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env_remove(Sandbox::CACHE_HOME_VARIABLE)
        .env_remove("HOME");
    let fmt = Outcome::of(&mut command);
    assert_snapshot!(fmt.assert_exit_code(0).stderr());
}

#[test]
fn fmt_stops_a_silent_git_clone_and_warns_once() {
    let (sandbox, _) = Sandbox::admitted("fmt_git_library_silent").with_git_library(None);
    let started = Instant::now();
    let fmt = sandbox.compiler_with_silent_git(&["fmt", "src/main.knv"]);
    assert!(started.elapsed() < Sandbox::INPUT_PATIENCE);
    let stderr = fmt.assert_exit_code(0).stderr();
    assert_eq!(
        stderr.matches("cannot load the project").count(),
        1,
        "{stderr}"
    );
    assert!(stderr.contains("git showed no progress"), "{stderr}");
}
