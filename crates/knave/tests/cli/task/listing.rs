use crate::support::lending_libraries::LendingLibraries;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn the_listing_shows_each_lending_library_as_a_block() {
    let sandbox = LendingLibraries::both("library_task_listing").with_file(
        "app/tasks/own.knv",
        "(deftask deploy () \"Deploys the app.\" (println \"deploying\"))\n",
    );
    let listing = sandbox.compiler_in("app", &["task"]);
    assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn the_listing_without_own_tasks_starts_with_the_first_block() {
    let listing =
        LendingLibraries::lint_only("library_task_listing_alone").compiler_in("app", &["task"]);
    assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn a_failing_library_drops_its_block_and_fails_the_listing() {
    let sandbox = LendingLibraries::both("library_task_listing_failure").with_file(
        "other/project.knv",
        "(defproject other (exported-tasks chek))\n",
    );
    let listing = sandbox.compiler_in("app", &["task"]);
    let listing = listing.assert_exit_code(1);
    assert_eq!(
        (listing.stdout(), listing.stderr().contains("error[L0367]")),
        (
            "lint\n  check [--path .]  Checks the files under a path.\n  where\n".to_string(),
            true
        )
    );
}

#[test]
fn a_project_without_tasks_or_lending_libraries_is_a_usage_error() {
    let task = Sandbox::admitted("task_no_tasks_no_lenders")
        .with_file("hints/project.knv", "(defproject hints)\n")
        .with_file(
            "app/project.knv",
            "(defproject app (libraries (hints :path \"../hints\")))\n",
        )
        .compiler_in("app", &["task", "check"]);
    assert_snapshot!(task.assert_exit_code(2).stderr());
}
