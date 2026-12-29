use crate::support::projects::PROJECT;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn repl_resolves_use_from_the_project_source_root() {
    let sandbox = Sandbox::admitted("project_repl").with_project(PROJECT);
    let repl = sandbox.compiler_reading("(use text/shout shout)\n(shout \"b\")\n", &["repl"]);
    assert_eq!(repl.assert_exit_code(0).stdout(), "\"b!\"\n");
}

#[test]
fn repl_with_a_root_reaches_the_project_libraries() {
    let sandbox = Sandbox::admitted("library_repl_root").with_fixture_tree("libraries");
    let repl = sandbox.compiler_reading_in(
        "app",
        "(use hints shout)\n(shout \"r\")\n",
        &["repl", "--root", "src"],
    );
    assert_eq!(repl.assert_exit_code(0).stdout(), "\"r!k\"\n");
}

#[test]
fn repl_in_a_project_with_crates_says_it_cannot_use_them_yet() {
    let repl = Sandbox::compiler_in_fixture("crates/app", &["repl"]);
    assert_snapshot!(repl.assert_exit_code(1).stderr());
}
