use crate::heavy_run::HeavyTestRun;
use crate::support::TestBinaryProbe;
use crate::{NO_FIXTURE_BY_NAME, SMALL_CHECK_FIXTURE_BY_NAME};

const SMALL_CHECK_FIXTURE_BY_WILDCARD: &str = "**/malformed_enum.kn?";

#[test]
fn a_local_heavy_stage_test_stops_before_any_fixture_with_the_refusal() {
    let output = TestBinaryProbe::of_test("check_fixtures").output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{errors}");
    assert_eq!(errors.matches(HeavyTestRun::REFUSAL).count(), 1, "{errors}");
}

#[test]
fn the_owner_override_probe_prints_one_notice() {
    let output = TestBinaryProbe::of_test("check_fixtures")
        .on_owner_override()
        .narrowed_by(SMALL_CHECK_FIXTURE_BY_WILDCARD)
        .output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    assert_eq!(
        errors.matches(&HeavyTestRun::override_notice()).count(),
        1,
        "{errors}"
    );
}

#[test]
fn a_local_heavy_stage_test_narrowed_to_named_fixtures_runs_and_counts_them() {
    let output = TestBinaryProbe::of_test("check_fixtures")
        .narrowed_by(SMALL_CHECK_FIXTURE_BY_NAME)
        .output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
    assert!(
        !errors.contains(&HeavyTestRun::override_notice()),
        "{errors}"
    );
    assert!(
        errors.contains("INSTA_GLOB_FILTER kept 1 fixtures in check_fixtures"),
        "{errors}"
    );
}

#[test]
fn a_named_glob_that_keeps_no_fixture_fails_the_stage_run() {
    let output = TestBinaryProbe::of_test("check_fixtures")
        .narrowed_by(NO_FIXTURE_BY_NAME)
        .output();
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(!output.status.success(), "{report}");
    assert!(
        report.contains("INSTA_GLOB_FILTER keeps no fixture"),
        "{report}"
    );
}
