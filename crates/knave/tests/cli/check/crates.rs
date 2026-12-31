use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn crate_requests_that_cannot_merge_are_an_error() {
    let check = Sandbox::check_fixture("crates/conflict-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_dev_crate_that_cannot_merge_with_a_dependency_is_an_error() {
    let check = Sandbox::check_fixture("crates/dev-conflict-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_dev_crate_that_cannot_merge_with_a_library_crate_is_an_error() {
    let check = Sandbox::check_fixture("crates/dev-library-conflict-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}
