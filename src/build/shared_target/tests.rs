use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::program_records::ProgramRecords;
use super::{ReportedUnits, SharedTarget};
use crate::build::crate_lock::CrateLock;
use crate::build::file_lock::FileLock;
use crate::language::Language;

struct SharedTargetFixture {
    root: PathBuf,
}

impl SharedTargetFixture {
    const PROFILE: &str = "debug";
    const FIRST: &str = "app-11111111";
    const SECOND: &str = "app-22222222";
    const OTHER: &str = "app-99999999";
    const FIRST_UNIT: &str = "aaaaaaaaaaaaaaaa";
    const SECOND_UNIT: &str = "bbbbbbbbbbbbbbbb";
    const DEPENDENCY: &str = "deps/libserde-cccccccccccccccc.rlib";
    const DEPENDENCY_UNIT: &str = "cccccccccccccccc";
    const INCREMENTAL_DATA: &str = "incremental/answer-0gqmmxg59a61m";
    const HIDDEN: &str = "deps/libold-eeeeeeeeeeeeeeee.rlib";
    const FILE_BYTES: usize = 100;
    const ONE_PROGRAM_BYTES: u64 = 350;
    const LONG_AGO: Duration = Duration::from_secs(24 * 60 * 60);

    fn new(test_name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("shared-target-{}-{test_name}", std::process::id()));
        fs::remove_dir_all(&root).ok();
        let fixture = Self { root };
        fixture.write(".cargo-lock");
        fixture
    }

    fn target(&self) -> PathBuf {
        self.root.join("target")
    }

    fn output(&self, name: &str) -> PathBuf {
        self.target().join(Self::PROFILE).join(name)
    }

    fn write(&self, name: &str) -> PathBuf {
        let path = self.output(name);
        fs::create_dir_all(path.parent().expect("the output has a directory"))
            .expect("the target is writable");
        fs::write(&path, [0; Self::FILE_BYTES]).expect("the target is writable");
        path
    }

    fn write_long_ago(&self, name: &str) {
        Self::backdate(&self.write(name));
    }

    fn directory_of(&self, target_name: &str) -> PathBuf {
        self.root.join("projects").join(target_name)
    }

    fn build(&self, target_name: &str, unit: &str) {
        let directory = self.directory_of(target_name);
        fs::create_dir_all(&directory).expect("the project is writable");
        let crate_name = target_name.replace('-', "_");
        self.write(target_name);
        self.write(&format!("deps/{crate_name}-{unit}"));
        self.write(&format!(".fingerprint/program-{unit}/invoked.timestamp"));
        self.record(target_name, &directory, &[]);
    }

    fn build_with_dependency(&self, target_name: &str, unit: &str) {
        self.build(target_name, unit);
        self.write_long_ago(Self::DEPENDENCY);
        self.record(
            target_name,
            &self.directory_of(target_name),
            &[Self::DEPENDENCY_UNIT],
        );
    }

    fn record(&self, target_name: &str, directory: &Path, units: &[&str]) {
        self.record_in(Self::PROFILE, target_name, directory, units);
    }

    fn record_in(&self, profile: &str, target_name: &str, directory: &Path, units: &[&str]) {
        let shared = SharedTarget::new(self.target());
        let record = shared
            .start_record(profile, target_name, directory)
            .expect("the record is writable");
        let units: BTreeSet<String> = units.iter().map(|unit| unit.to_string()).collect();
        shared
            .finish_record(record, ReportedUnits::All(units))
            .expect("the record is writable");
    }

    fn build_incremental_release(&self, target_name: &str) -> PathBuf {
        let directory = self.directory_of(target_name);
        fs::create_dir_all(&directory).expect("the project is writable");
        self.write("../release/.cargo-lock");
        let data = format!(
            "../release/incremental/{}-3dw4fop5ncnls",
            target_name.replace('-', "_")
        );
        self.write_long_ago(&data);
        self.record_in("release", target_name, &directory, &[]);
        self.output(&data)
    }

    fn delete_project(&self, target_name: &str) {
        fs::remove_dir_all(self.directory_of(target_name)).expect("the project is removable");
    }

    fn sweep(&self) {
        self.sweep_to(SharedTarget::MAXIMUM_BYTES);
    }

    fn sweep_to(&self, maximum_bytes: u64) {
        self.sweep_before_building(Self::OTHER, maximum_bytes);
    }

    fn sweep_before_building(&self, target_name: &str, maximum_bytes: u64) {
        SharedTarget {
            root: self.target(),
            maximum_bytes,
        }
        .remove_unused_output(Self::PROFILE, target_name);
    }

    fn build_with_path_crate(&self, target_name: &str, unit: &str) {
        self.build(target_name, unit);
        self.write("deps/libanswer-cccccccccccccccc.rlib");
        self.write(".fingerprint/answer-cccccccccccccccc/invoked.timestamp");
        self.write(".fingerprint/answer-cccccccccccccccc/dep-lib-answer");
        self.wait_for_a_later_time();
        self.write(&format!("{}/dep-graph.bin", Self::INCREMENTAL_DATA));
        self.record(
            target_name,
            &self.directory_of(target_name),
            &[Self::DEPENDENCY_UNIT],
        );
    }

    fn compile_build_script(&self, target_name: &str, unit: &str) {
        let fingerprint = format!(".fingerprint/answer-{unit}");
        self.write(&format!("{fingerprint}/invoked.timestamp"));
        self.write(&format!(
            "{fingerprint}/dep-build-script-build-script-build"
        ));
        self.record(target_name, &self.directory_of(target_name), &[unit]);
        self.wait_for_a_later_time();
    }

    fn write_build_script_data(&self) -> PathBuf {
        let data = "incremental/build_script_build-1hb8ih4p4113e";
        self.write(&format!("{data}/dep-graph.bin"));
        self.output(data)
    }

    fn holds_incremental_data(&self) -> bool {
        self.output(Self::INCREMENTAL_DATA).exists()
    }

    fn holds_program(&self, target_name: &str, unit: &str) -> bool {
        let crate_name = target_name.replace('-', "_");
        let outputs = [
            target_name.to_string(),
            format!("deps/{crate_name}-{unit}"),
            format!(".fingerprint/program-{unit}"),
        ];
        let present = outputs
            .iter()
            .filter(|name| self.output(name).exists())
            .count();
        assert!(
            present == 0 || present == outputs.len(),
            "{target_name} is removed whole"
        );
        present > 0
    }

    fn holds_first(&self) -> bool {
        self.holds_program(Self::FIRST, Self::FIRST_UNIT)
    }

    fn holds_second(&self) -> bool {
        self.holds_program(Self::SECOND, Self::SECOND_UNIT)
    }

    fn build_both(&self) {
        self.build(Self::FIRST, Self::FIRST_UNIT);
        self.wait_for_a_later_time();
        self.build(Self::SECOND, Self::SECOND_UNIT);
    }

    fn sweep_all_there_is(&self) {
        self.wait_for_a_later_time();
        self.sweep();
        self.wait_for_a_later_time();
    }

    fn hide_old_output(&self) {
        self.write_long_ago(Self::HIDDEN);
        Self::backdate(&self.output("deps"));
    }

    fn holds_hidden_output(&self) -> bool {
        self.output(Self::HIDDEN).exists()
    }

    fn backdate(path: &Path) {
        File::open(path)
            .and_then(|entry| entry.set_modified(SystemTime::now() - Self::LONG_AGO))
            .expect("the output takes a time");
    }

    fn wait_for_a_later_time(&self) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

impl Drop for SharedTargetFixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).ok();
    }
}

#[test]
fn a_program_goes_when_its_build_directory_is_gone() {
    let fixture = SharedTargetFixture::new("abandoned");
    fixture.build_both();
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(!fixture.holds_first());
    assert!(fixture.holds_second());
}

#[test]
fn dependencies_stay_when_the_only_project_that_used_them_is_gone() {
    let fixture = SharedTargetFixture::new("kept_dependency");
    fixture.build_with_dependency(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    fixture.sweep();
    assert!(!fixture.holds_first());
    assert!(fixture.output(SharedTargetFixture::DEPENDENCY).exists());
}

#[test]
fn dependencies_of_a_gone_project_go_when_they_pass_the_limit() {
    let fixture = SharedTargetFixture::new("dropped_dependency");
    fixture.build_with_dependency(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep_to(0);
    assert!(!fixture.output(SharedTargetFixture::DEPENDENCY).exists());
}

#[test]
fn a_gone_project_leaves_no_record_once_a_newer_build_covers_its_dependencies() {
    let fixture = SharedTargetFixture::new("obsolete_record");
    fixture.build_with_dependency(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.wait_for_a_later_time();
    fixture.build_with_dependency(
        SharedTargetFixture::SECOND,
        SharedTargetFixture::SECOND_UNIT,
    );
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    let programs: Vec<String> = ProgramRecords::under(&fixture.target())
        .newest_first()
        .iter()
        .map(|record| record.program().to_string())
        .collect();
    assert_eq!(programs, ["debug-app_22222222"]);
}

#[test]
fn past_the_limit_the_program_built_longest_ago_goes() {
    let fixture = SharedTargetFixture::new("limit");
    fixture.build_both();
    fixture.sweep_to(SharedTargetFixture::ONE_PROGRAM_BYTES);
    assert!(!fixture.holds_first());
    assert!(fixture.holds_second());
}

#[test]
fn past_the_limit_a_program_that_a_command_is_building_stays() {
    let fixture = SharedTargetFixture::new("building");
    fixture.build_both();
    let _lock = CrateLock::acquire(&fixture.directory_of(SharedTargetFixture::FIRST), || {
        panic!("no other build holds the lock")
    })
    .expect("the crate locks");
    fixture.sweep_to(SharedTargetFixture::ONE_PROGRAM_BYTES);
    assert!(fixture.holds_first());
}

#[test]
fn nothing_goes_while_cargo_builds_in_the_target() {
    let fixture = SharedTargetFixture::new("cargo_lock");
    fixture.build_both();
    fixture.delete_project(SharedTargetFixture::FIRST);
    let cargo_lock = FileLock::try_acquire(&fixture.output(".cargo-lock"))
        .expect("the lock file opens")
        .expect("no other process holds the lock");
    fixture.sweep();
    assert!(fixture.holds_first());
    drop(cargo_lock);
    fixture.sweep();
    assert!(!fixture.holds_first());
}

#[test]
fn old_output_without_a_record_goes_and_new_output_stays() {
    let fixture = SharedTargetFixture::new("unrecorded");
    let old = [
        "app-33333333",
        "app-33333333.d",
        "deps/app_33333333-dddddddddddddddd",
        "deps/libold-eeeeeeeeeeeeeeee.rlib",
    ];
    old.iter().for_each(|name| fixture.write_long_ago(name));
    let new = [
        "app-44444444",
        "deps/libnew-ffffffffffffffff.rlib",
        "incremental/app_44444444-3dw4fop5ncnls",
    ];
    for name in new {
        fixture.write(name);
    }
    fixture.write_long_ago("incremental/app_33333333-3dw4fop5ncnls");
    fixture.sweep();
    assert!(old.iter().all(|name| !fixture.output(name).exists()));
    assert!(
        !fixture
            .output("incremental/app_33333333-3dw4fop5ncnls")
            .exists()
    );
    assert!(new.iter().all(|name| fixture.output(name).exists()));
}

#[test]
fn output_with_a_name_that_no_unit_has_stays() {
    let fixture = SharedTargetFixture::new("unknown");
    let unknown = ["CACHEDIR.TAG", "deps/notes.txt", "build/serde/notes.txt"];
    unknown.iter().for_each(|name| fixture.write_long_ago(name));
    fixture.sweep();
    assert!(unknown.iter().all(|name| fixture.output(name).exists()));
}

#[test]
fn output_under_a_platform_directory_goes_too() {
    let fixture = SharedTargetFixture::new("platform");
    fixture.write("../fake-platform/debug/.cargo-lock");
    let old = "../fake-platform/debug/deps/libold-eeeeeeeeeeeeeeee.rlib";
    fixture.write_long_ago(old);
    fixture.sweep();
    assert!(!fixture.output(old).exists());
}

#[test]
fn a_failed_build_keeps_the_dependencies_that_the_last_build_used() {
    let fixture = SharedTargetFixture::new("failed");
    fixture.build_with_dependency(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    let shared = SharedTarget::new(fixture.target());
    let record = shared
        .start_record(
            SharedTargetFixture::PROFILE,
            SharedTargetFixture::FIRST,
            &fixture.directory_of(SharedTargetFixture::FIRST),
        )
        .expect("the record is writable");
    shared
        .finish_record(record, ReportedUnits::Some(BTreeSet::new()))
        .expect("the record is writable");
    fixture.sweep();
    assert!(fixture.output(SharedTargetFixture::DEPENDENCY).exists());
}

#[test]
fn a_live_program_stays_before_the_dependencies_of_a_gone_one() {
    let fixture = SharedTargetFixture::new("live_first");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.wait_for_a_later_time();
    fixture.build_with_dependency(
        SharedTargetFixture::SECOND,
        SharedTargetFixture::SECOND_UNIT,
    );
    fixture.delete_project(SharedTargetFixture::SECOND);
    fixture.sweep_to(SharedTargetFixture::ONE_PROGRAM_BYTES);
    assert!(fixture.holds_first());
    assert!(!fixture.output(SharedTargetFixture::DEPENDENCY).exists());
}

#[test]
fn past_the_limit_an_older_program_goes_even_when_it_would_fit() {
    let fixture = SharedTargetFixture::new("older_small");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.wait_for_a_later_time();
    fixture.build_with_dependency(
        SharedTargetFixture::SECOND,
        SharedTargetFixture::SECOND_UNIT,
    );
    fixture.sweep_to(SharedTargetFixture::ONE_PROGRAM_BYTES);
    assert!(!fixture.holds_first());
    assert!(!fixture.holds_second());
}

#[test]
fn a_dependency_recorded_by_its_package_stays() {
    let fixture = SharedTargetFixture::new("package");
    fixture.write_long_ago(".fingerprint/fake-shapes-dddddddddddddddd");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.record(
        SharedTargetFixture::FIRST,
        &fixture.directory_of(SharedTargetFixture::FIRST),
        &["fake-shapes"],
    );
    fixture.sweep();
    let fingerprint = fixture.output(".fingerprint/fake-shapes-dddddddddddddddd");
    assert!(fingerprint.exists());
}

#[test]
fn a_record_that_a_stopped_command_left_unfinished_keeps_nothing() {
    let fixture = SharedTargetFixture::new("unfinished");
    fixture.build_with_dependency(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    let records = fixture
        .target()
        .join(format!("{}-programs", Language::NAME));
    fs::rename(
        records.join("debug-app_11111111"),
        records.join(".1-debug-app_11111111"),
    )
    .expect("the record is writable");
    fixture.sweep();
    assert!(!fixture.output(SharedTargetFixture::DEPENDENCY).exists());
}

#[test]
fn past_the_limit_the_program_that_is_built_next_stays_and_a_newer_one_goes() {
    let fixture = SharedTargetFixture::new("built_next");
    fixture.build_both();
    fixture.sweep_before_building(
        SharedTargetFixture::FIRST,
        SharedTargetFixture::ONE_PROGRAM_BYTES,
    );
    assert!(fixture.holds_first());
    assert!(!fixture.holds_second());
}

#[test]
fn a_program_that_passes_the_limit_alone_stays_while_it_is_built_next() {
    let fixture = SharedTargetFixture::new("built_next_alone");
    fixture.build_with_dependency(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.sweep_before_building(SharedTargetFixture::FIRST, 0);
    assert!(fixture.holds_first());
    assert!(fixture.output(SharedTargetFixture::DEPENDENCY).exists());
}

#[test]
fn incremental_data_of_a_path_crate_stays_with_a_program_that_uses_it() {
    let fixture = SharedTargetFixture::new("incremental_kept");
    fixture.build_with_path_crate(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.sweep();
    assert!(fixture.holds_incremental_data());
}

#[test]
fn incremental_data_of_a_path_crate_goes_with_the_programs_that_used_it() {
    let fixture = SharedTargetFixture::new("incremental_gone");
    fixture.build_with_path_crate(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(!fixture.holds_incremental_data());
}

#[test]
fn incremental_data_of_a_path_crate_counts_toward_the_limit() {
    let fixture = SharedTargetFixture::new("incremental_counted");
    fixture.build_with_path_crate(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    let crate_bytes = 300;
    fixture.sweep_to(SharedTargetFixture::ONE_PROGRAM_BYTES + crate_bytes);
    assert!(!fixture.holds_first());
    assert!(!fixture.holds_incremental_data());
}

#[test]
fn incremental_data_belongs_to_the_last_crate_that_started_before_it() {
    let fixture = SharedTargetFixture::new("incremental_writer");
    fixture.build_with_path_crate(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.wait_for_a_later_time();
    fixture.write(".fingerprint/answer-dddddddddddddddd/invoked.timestamp");
    fixture.write(".fingerprint/answer-dddddddddddddddd/dep-lib-answer");
    fixture.build(
        SharedTargetFixture::SECOND,
        SharedTargetFixture::SECOND_UNIT,
    );
    fixture.record(
        SharedTargetFixture::SECOND,
        &fixture.directory_of(SharedTargetFixture::SECOND),
        &["dddddddddddddddd"],
    );
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(!fixture.holds_incremental_data());
}

#[test]
fn incremental_data_of_a_build_script_belongs_to_the_newest_one_that_started_before_it() {
    let fixture = SharedTargetFixture::new("incremental_newest_writer");
    fixture.build_both();
    for (program, unit) in [
        (SharedTargetFixture::FIRST, "cccccccccccccccc"),
        (SharedTargetFixture::SECOND, "dddddddddddddddd"),
    ] {
        fixture.compile_build_script(program, unit);
    }
    let data = fixture.write_build_script_data();
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(data.exists());
}

#[test]
fn incremental_data_of_a_build_script_goes_with_the_programs_that_used_it() {
    let fixture = SharedTargetFixture::new("incremental_build_script_gone");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.compile_build_script(
        SharedTargetFixture::FIRST,
        SharedTargetFixture::DEPENDENCY_UNIT,
    );
    let data = fixture.write_build_script_data();
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(!data.exists());
}

#[test]
fn an_old_temporary_directory_of_the_compiler_goes_and_a_new_one_stays() {
    let fixture = SharedTargetFixture::new("temporary");
    fixture.write_long_ago("deps/rustcDnDbc2/symbols.o");
    SharedTargetFixture::backdate(&fixture.output("deps/rustcDnDbc2"));
    fixture.write("deps/rmetaSRcF0H/full.rmeta");
    fixture.sweep();
    assert!(!fixture.output("deps/rustcDnDbc2").exists());
    assert!(fixture.output("deps/rmetaSRcF0H").exists());
}

#[test]
fn a_temporary_directory_of_the_compiler_counts_toward_the_limit() {
    let fixture = SharedTargetFixture::new("temporary_counted");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.write("deps/rmetaSRcF0H/full.rmeta");
    fixture.sweep_to(SharedTargetFixture::ONE_PROGRAM_BYTES);
    assert!(!fixture.holds_first());
}

#[test]
fn incremental_data_of_a_release_program_stays_while_its_project_exists() {
    let fixture = SharedTargetFixture::new("release_data_kept");
    let data = fixture.build_incremental_release(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(data.exists());
}

#[test]
fn incremental_data_of_a_release_program_goes_with_its_project() {
    let fixture = SharedTargetFixture::new("release_data_gone");
    let data = fixture.build_incremental_release(SharedTargetFixture::FIRST);
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(!data.exists());
}

#[test]
fn incremental_data_of_a_release_program_counts_toward_the_limit() {
    let fixture = SharedTargetFixture::new("release_data_counted");
    let data = fixture.build_incremental_release(SharedTargetFixture::FIRST);
    fixture.sweep_to(SharedTargetFixture::FILE_BYTES as u64 - 1);
    assert!(!data.exists());
}

#[test]
fn incremental_data_that_an_earlier_version_left_for_a_debug_program_goes() {
    let fixture = SharedTargetFixture::new("debug_data");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    let data = "incremental/app_11111111-3dw4fop5ncnls";
    fixture.write_long_ago(data);
    fixture.sweep();
    assert!(fixture.holds_first());
    assert!(!fixture.output(data).exists());
}

#[test]
fn a_sweep_waits_until_a_build_writes_crates() {
    let fixture = SharedTargetFixture::new("mark_crates");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.sweep_all_there_is();
    fixture.hide_old_output();
    fixture.write("app-11111111.d");
    fixture.sweep();
    assert!(fixture.holds_hidden_output());
    fixture.write("deps/app_11111111-aaaaaaaaaaaaaaaa.o");
    fixture.sweep();
    assert!(!fixture.holds_hidden_output());
}

#[test]
fn a_program_built_from_crates_in_another_directory_is_a_reason_to_sweep() {
    let fixture = SharedTargetFixture::new("mark_program");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.sweep_all_there_is();
    fixture.hide_old_output();
    fixture.write(SharedTargetFixture::FIRST);
    fixture.sweep();
    assert!(!fixture.holds_hidden_output());
}

#[test]
fn a_project_deleted_after_a_sweep_is_a_reason_to_sweep_once() {
    let fixture = SharedTargetFixture::new("mark_deleted");
    fixture.build_with_dependency(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.sweep_all_there_is();
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.sweep_all_there_is();
    assert!(!fixture.holds_first());
    fixture.hide_old_output();
    fixture.sweep();
    assert!(fixture.holds_hidden_output());
}

#[test]
fn a_directory_past_the_limit_is_a_reason_to_sweep() {
    let fixture = SharedTargetFixture::new("mark_limit");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.wait_for_a_later_time();
    fixture.sweep_before_building(SharedTargetFixture::FIRST, 0);
    assert!(fixture.holds_first());
    fixture.sweep_to(0);
    assert!(!fixture.holds_first());
}

#[test]
fn output_that_was_too_new_to_remove_is_a_reason_to_sweep() {
    for name in ["deps/libnew-ffffffffffffffff.rlib", "deps/rmetaSRcF0H"] {
        let fixture = SharedTargetFixture::new("mark_young");
        fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
        fs::create_dir_all(fixture.output(name)).expect("the target is writable");
        fixture.sweep_all_there_is();
        SharedTargetFixture::backdate(&fixture.output(name));
        fixture.sweep();
        assert!(!fixture.output(name).exists(), "{name}");
    }
}

#[test]
fn a_deleted_project_that_a_sweep_did_not_settle_is_a_reason_to_sweep() {
    let fixture = SharedTargetFixture::new("mark_unsettled");
    fixture.build(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.delete_project(SharedTargetFixture::FIRST);
    fixture.wait_for_a_later_time();
    fixture.sweep_before_building(SharedTargetFixture::FIRST, SharedTarget::MAXIMUM_BYTES);
    assert!(fixture.holds_first());
    fixture.sweep();
    assert!(!fixture.holds_first());
}
