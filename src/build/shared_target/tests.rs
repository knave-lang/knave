use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use super::crate_units::CrateUnits;
use super::program_records::ProgramRecords;
use super::unhashed_crate::UnhashedCrate;
use super::{ProgramName, ProgramRecord, ReportedUnits, SharedTarget};
use crate::build::crate_lock::CrateLock;
use crate::build::file_lock::FileLock;
use crate::build::target_crate_name::TargetCrateName;
use crate::language::Language;

struct CargoRun {
    units: ReportedUnits,
    built: Option<PathBuf>,
}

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
    const CARGO_LOCK: &str = ".cargo-lock";
    const TIME_TO_GIVE_UP: Duration = Duration::from_secs(20);
    const LONG_AGO: Duration = Duration::from_secs(24 * 60 * 60);

    fn new(test_name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("shared-target-{}-{test_name}", std::process::id()));
        fs::remove_dir_all(&root).ok();
        let fixture = Self { root };
        fixture.write(Self::CARGO_LOCK);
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
        let crate_name = TargetCrateName::of(target_name);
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
            .finish_record(
                record,
                &Self::hashed_units(units),
                Some(&self.output(target_name)),
            )
            .expect("the record is writable");
    }

    fn hashed_units(hashed: BTreeSet<String>) -> ReportedUnits {
        ReportedUnits {
            hashed: CrateUnits {
                other: hashed,
                ..CrateUnits::default()
            },
            ..ReportedUnits::default()
        }
    }

    fn build_incremental_release(&self, target_name: &str) -> PathBuf {
        let directory = self.directory_of(target_name);
        fs::create_dir_all(&directory).expect("the project is writable");
        self.write("../release/.cargo-lock");
        let data = format!(
            "../release/incremental/{}-3dw4fop5ncnls",
            TargetCrateName::of(target_name)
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
        self.wait_until_no_child_process_holds_the_lock();
        self.sweep_at_once(target_name, maximum_bytes);
    }

    fn wait_until_no_child_process_holds_the_lock(&self) {
        let give_up = Instant::now() + Self::TIME_TO_GIVE_UP;
        while FileLock::is_held(&self.output(Self::CARGO_LOCK)) {
            assert!(Instant::now() < give_up, "the lock stays held");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn sweep_at_once(&self, target_name: &str, maximum_bytes: u64) {
        SharedTarget {
            root: self.target(),
            maximum_bytes,
        }
        .remove_unused_output(Self::PROFILE, target_name);
    }

    fn build_with_path_crate(&self, target_name: &str, unit: &str) {
        self.build(target_name, unit);
        self.write("deps/libanswer-cccccccccccccccc.rlib");
        self.record_build(
            target_name,
            Self::path_crate(&[Self::DEPENDENCY_UNIT]),
            || {
                self.compile(
                    Self::DEPENDENCY_UNIT,
                    "dep-lib-answer",
                    Self::INCREMENTAL_DATA,
                );
            },
        );
    }

    fn record_build(&self, target_name: &str, cargo_run: CargoRun, run_cargo: impl FnOnce()) {
        let record = self.start_build(target_name);
        run_cargo();
        self.finish_build(record, cargo_run);
    }

    fn start_build(&self, target_name: &str) -> ProgramRecord {
        let directory = self.directory_of(target_name);
        fs::create_dir_all(&directory).expect("the project is writable");
        let record = SharedTarget::new(self.target())
            .start_record(Self::PROFILE, target_name, &directory)
            .expect("the record is writable");
        self.wait_for_a_later_time();
        record
    }

    fn finish_build(&self, record: ProgramRecord, cargo_run: CargoRun) {
        SharedTarget::new(self.target())
            .finish_record(record, &cargo_run.units, cargo_run.built.as_deref())
            .expect("the record is writable");
        self.wait_for_a_later_time();
    }

    fn path_crate(units: &[&str]) -> CargoRun {
        CargoRun {
            units: ReportedUnits {
                hashed: CrateUnits {
                    other: units.iter().map(|unit| unit.to_string()).collect(),
                    ..CrateUnits::default()
                },
                path_packages: BTreeSet::from(["answer".to_string()]),
                ..ReportedUnits::default()
            },
            built: Some(PathBuf::from("app")),
        }
    }

    fn fresh_path_crate(unit: &str) -> CargoRun {
        let mut cargo_run = Self::path_crate(&[]);
        cargo_run.units.hashed.fresh.insert(unit.to_string());
        cargo_run
    }

    fn fresh_unhashed_crate(built: Option<PathBuf>) -> CargoRun {
        Self::unhashed_crate_compiled(0, built)
    }

    fn unhashed_crate_compiled(times: usize, built: Option<PathBuf>) -> CargoRun {
        CargoRun {
            units: ReportedUnits {
                unhashed_crates: BTreeMap::from([(UnhashedCrate::new("answer", "answer"), times)]),
                ..Self::path_crate(&[]).units
            },
            built,
        }
    }

    fn start_program(&self, target_name: &str) {
        let crate_name = TargetCrateName::of(target_name);
        let unit = Self::FIRST_UNIT;
        self.write(&format!("deps/{crate_name}-{unit}.d"));
        self.write(&format!(".fingerprint/program-{unit}/invoked.timestamp"));
        self.wait_for_a_later_time();
    }

    fn compile_two_copies(&self) {
        self.compile(
            "dddddddddddddddd",
            "dep-lib-answer",
            "incremental/answer-1other",
        );
        self.compile("cccccccccccccccc", "dep-lib-answer", Self::INCREMENTAL_DATA);
    }

    fn compile(&self, unit: &str, crate_file: &str, data: &str) {
        self.start_crate("answer", unit, crate_file);
        self.write(&format!("{data}/dep-graph.bin"));
        self.wait_for_a_later_time();
        self.write_text(&format!(".fingerprint/answer-{unit}/lib-answer"), unit);
        self.wait_for_a_later_time();
    }

    fn start_crate(&self, package: &str, unit: &str, crate_file: &str) {
        self.write(&format!(".fingerprint/{package}-{unit}/invoked.timestamp"));
        self.write(&format!(".fingerprint/{package}-{unit}/{crate_file}"));
        self.wait_for_a_later_time();
    }

    fn compile_at_once_with(&self, unit: &str, crate_file: &str, other_data: &str) {
        let (crate_data, _) = other_data.rsplit_once('-').expect("the data has a hash");
        self.start_crate("answer", unit, crate_file);
        for data in [other_data, &format!("{crate_data}-1own")] {
            let (_, hash) = data.rsplit_once('-').expect("the data has a hash");
            self.write(&format!("{data}/s-1/{hash}-object.o"));
        }
        self.wait_for_a_later_time();
        self.write_text(&format!(".fingerprint/answer-{unit}/lib-answer"), unit);
        self.wait_for_a_later_time();
    }

    fn link(&self, package: &str, unit: &str, dependency: &str) {
        let hash = u64::from_str_radix(dependency, 16)
            .expect("a unit is a number")
            .swap_bytes();
        self.write_text(
            &format!(".fingerprint/{package}-{unit}/details.json"),
            &format!(r#"{{"deps":[[1,"dependency",false,{hash}]]}}"#),
        );
    }

    fn write_text(&self, name: &str, text: &str) {
        fs::write(self.write(name), text).expect("the target is writable");
    }

    fn write_copied_program(&self, target_name: &str, unit: &str) -> PathBuf {
        let output = self.write(&format!("deps/{}-{unit}", TargetCrateName::of(target_name)));
        let copy = self.output(target_name);
        fs::remove_file(&copy).ok();
        fs::hard_link(output, &copy).expect("the target is writable");
        copy
    }

    fn recorded_names(&self, target_name: &str) -> Vec<String> {
        let program = ProgramName::of(Self::PROFILE, target_name);
        let mut names: Vec<String> = ProgramRecords::under(&self.target())
            .newest_first()
            .iter()
            .find(|record| *record.program() == program)
            .map(|record| record.output().names().map(str::to_string).collect())
            .unwrap_or_default();
        names.sort();
        names
    }

    fn holds_incremental_data(&self) -> bool {
        self.output(Self::INCREMENTAL_DATA).exists()
    }

    fn holds_program(&self, target_name: &str, unit: &str) -> bool {
        let crate_name = TargetCrateName::of(target_name);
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
    let cargo_lock = FileLock::try_acquire(&fixture.output(SharedTargetFixture::CARGO_LOCK))
        .expect("the lock file opens")
        .expect("no other process holds the lock");
    fixture.sweep_at_once(SharedTargetFixture::OTHER, SharedTarget::MAXIMUM_BYTES);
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
        .finish_record(record, &ReportedUnits::default(), None)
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
fn a_record_names_the_data_that_each_crate_it_used_wrote() {
    let fixture = SharedTargetFixture::new("data_writer");
    let other_data = "incremental/answer-1other";
    fixture.compile(
        "cccccccccccccccc",
        "dep-lib-answer",
        SharedTargetFixture::INCREMENTAL_DATA,
    );
    fixture.compile("dddddddddddddddd", "dep-lib-answer", other_data);
    let reported = SharedTargetFixture::path_crate(&["cccccccccccccccc"]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_record_names_the_data_of_a_build_script_and_not_of_another_crate() {
    let fixture = SharedTargetFixture::new("data_script");
    let reported = SharedTargetFixture::path_crate(&["cccccccccccccccc"]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile(
            "cccccccccccccccc",
            "dep-build-script-build-script-build",
            "incremental/build_script_build-1hb8ih4p4113e",
        );
        fixture.write("incremental/other-1hb8ih4p4113e/dep-graph.bin");
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["build_script_build-1hb8ih4p4113e", "cccccccccccccccc"]
    );
}

#[test]
fn a_record_names_the_data_of_a_crate_that_did_not_finish() {
    let fixture = SharedTargetFixture::new("data_unfinished");
    let reported = SharedTargetFixture::path_crate(&["cccccccccccccccc"]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.start_crate("answer", "cccccccccccccccc", "dep-lib-answer");
        fixture.write("incremental/answer-0gqmmxg59a61m/dep-graph.bin");
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_build_that_waited_names_only_the_data_of_its_own_crate() {
    let fixture = SharedTargetFixture::new("waited_hashed");
    let reported = SharedTargetFixture::path_crate(&["cccccccccccccccc"]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile_two_copies();
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_failed_build_that_waited_names_only_its_own_crate_without_a_hash() {
    let fixture = SharedTargetFixture::new("waited_unhashed");
    let reported = SharedTargetFixture::unhashed_crate_compiled(1, None);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile_two_copies();
        fixture.start_program(SharedTargetFixture::FIRST);
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_failed_build_names_each_unit_of_a_crate_that_it_compiled_twice() {
    let fixture = SharedTargetFixture::new("unhashed_twice");
    let reported = SharedTargetFixture::unhashed_crate_compiled(2, None);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile_two_copies();
        fixture.start_program(SharedTargetFixture::FIRST);
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        [
            "answer-0gqmmxg59a61m",
            "answer-1other",
            "cccccccccccccccc",
            "dddddddddddddddd"
        ]
    );
}

#[test]
fn a_failed_build_names_no_crate_that_another_build_compiled_after_its_program_started() {
    let fixture = SharedTargetFixture::new("later_build");
    let record = fixture.start_build(SharedTargetFixture::FIRST);
    let data = SharedTargetFixture::INCREMENTAL_DATA;
    fixture.compile("cccccccccccccccc", "dep-lib-answer", data);
    fixture.start_program(SharedTargetFixture::FIRST);
    fixture.compile("dddddddddddddddd", "dep-lib-answer", "incremental/answer-1");
    let reported = SharedTargetFixture::unhashed_crate_compiled(1, None);
    fixture.finish_build(record, reported);
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_failed_build_that_did_not_reach_its_program_names_no_crate_of_another_build() {
    let fixture = SharedTargetFixture::new("earlier_build");
    fixture.compile_two_copies();
    fixture.start_program(SharedTargetFixture::FIRST);
    let reported = SharedTargetFixture::unhashed_crate_compiled(1, None);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.write("deps/app_22222222-bbbbbbbbbbbbbbbb.d");
        fixture.write(".fingerprint/program-bbbbbbbbbbbbbbbb/invoked.timestamp");
    });
    assert!(
        fixture
            .recorded_names(SharedTargetFixture::FIRST)
            .is_empty()
    );
}

#[test]
fn a_crate_that_did_not_finish_takes_no_data_of_a_crate_that_started_later() {
    let fixture = SharedTargetFixture::new("unfinished_then_other");
    let reported = SharedTargetFixture::path_crate(&["cccccccccccccccc"]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.start_crate("answer", "cccccccccccccccc", "dep-lib-answer");
        fixture.compile("dddddddddddddddd", "dep-lib-answer", "incremental/answer-1");
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["cccccccccccccccc"]
    );
}

#[test]
fn a_record_names_the_data_of_only_its_own_build_script_when_two_compiled_at_once() {
    let fixture = SharedTargetFixture::new("scripts_at_once");
    let script = "dep-build-script-build-script-build";
    let (own, other) = ("cccccccccccccccc", "dddddddddddddddd");
    fixture.write(&format!(".fingerprint/other-{other}/invoked.timestamp"));
    fixture.write(&format!(".fingerprint/other-{other}/{script}"));
    fixture.compile_at_once_with(own, script, "incremental/build_script_build-1other");
    fixture.write_text(
        &format!("build/answer-{own}/build-script-build"),
        "ELF 1own-object 1other",
    );
    let reported = SharedTargetFixture::path_crate(&[own]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["build_script_build-1own", own]
    );
}

#[test]
fn a_record_names_the_data_of_both_crates_when_no_output_tells_them_apart() {
    let fixture = SharedTargetFixture::new("no_output");
    let own = "cccccccccccccccc";
    fixture.compile_at_once_with(own, "dep-lib-answer", "incremental/answer-1other");
    let reported = SharedTargetFixture::path_crate(&[own]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-1other", "answer-1own", own]
    );
}

#[test]
fn incremental_data_stays_when_another_program_compiles_the_same_crate_with_other_settings() {
    let fixture = SharedTargetFixture::new("data_settings");
    fixture.build_with_path_crate(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    let reported = SharedTargetFixture::path_crate(&[SharedTargetFixture::DEPENDENCY_UNIT]);
    fixture.record_build(SharedTargetFixture::SECOND, reported, || {
        fixture.compile(
            SharedTargetFixture::DEPENDENCY_UNIT,
            "dep-lib-answer",
            "incremental/answer-1other",
        );
    });
    SharedTargetFixture::backdate(&fixture.output(SharedTargetFixture::INCREMENTAL_DATA));
    fixture.sweep();
    assert!(fixture.holds_incremental_data());
    assert!(fixture.output("incremental/answer-1other").exists());
}

#[test]
fn a_record_names_the_unit_of_a_crate_without_a_hash_that_its_program_links() {
    let fixture = SharedTargetFixture::new("unhashed_linked");
    fixture.compile(
        "cccccccccccccccc",
        "dep-lib-answer",
        "incremental/answer-1used",
    );
    fixture.compile(
        "dddddddddddddddd",
        "dep-lib-answer",
        "incremental/answer-1other",
    );
    fixture.link(
        "program",
        SharedTargetFixture::FIRST_UNIT,
        "cccccccccccccccc",
    );
    let built =
        fixture.write_copied_program(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    let reported = SharedTargetFixture::fresh_unhashed_crate(Some(built));
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-1used", "cccccccccccccccc"]
    );
}

#[test]
fn a_crate_without_a_hash_is_found_through_each_kind_of_crate_that_links_it() {
    let fixture = SharedTargetFixture::new("unhashed_chain");
    for unit in ["cccccccccccccccc", "dddddddddddddddd", "eeeeeeeeeeeeeeee"] {
        fixture.compile(unit, "dep-lib-answer", "incremental/other-1");
    }
    fixture.link("hashed", "ffffffffffffffff", "cccccccccccccccc");
    fixture.link("answer", "cccccccccccccccc", "dddddddddddddddd");
    let mut reported = SharedTargetFixture::fresh_unhashed_crate(None);
    reported
        .units
        .hashed
        .other
        .insert("ffffffffffffffff".to_string());
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["cccccccccccccccc", "dddddddddddddddd", "ffffffffffffffff"]
    );
}

#[test]
fn a_program_that_was_built_with_other_settings_before_names_no_crate() {
    let fixture = SharedTargetFixture::new("unhashed_settings");
    fixture.compile("cccccccccccccccc", "dep-lib-answer", "incremental/other-1");
    fixture.compile("dddddddddddddddd", "dep-lib-answer", "incremental/other-1");
    fixture.link(
        "program",
        SharedTargetFixture::FIRST_UNIT,
        "cccccccccccccccc",
    );
    fixture.link(
        "program",
        SharedTargetFixture::SECOND_UNIT,
        "dddddddddddddddd",
    );
    fixture.write_copied_program(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.wait_for_a_later_time();
    let built =
        fixture.write_copied_program(SharedTargetFixture::FIRST, SharedTargetFixture::SECOND_UNIT);
    let reported = SharedTargetFixture::fresh_unhashed_crate(Some(built));
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["dddddddddddddddd"]
    );
}

#[test]
fn a_program_whose_copy_has_another_time_names_the_crates_of_each_of_its_builds() {
    let fixture = SharedTargetFixture::new("unhashed_copied");
    fixture.compile("cccccccccccccccc", "dep-lib-answer", "incremental/other-1");
    fixture.compile("dddddddddddddddd", "dep-lib-answer", "incremental/other-1");
    fixture.link(
        "program",
        SharedTargetFixture::FIRST_UNIT,
        "cccccccccccccccc",
    );
    fixture.write(&format!(
        "deps/app_11111111-{}",
        SharedTargetFixture::FIRST_UNIT
    ));
    fixture.wait_for_a_later_time();
    let built = fixture.write(SharedTargetFixture::FIRST);
    let reported = SharedTargetFixture::fresh_unhashed_crate(Some(built));
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["cccccccccccccccc"]
    );
}

#[test]
fn a_failed_build_names_the_crate_without_a_hash_that_it_compiled() {
    let fixture = SharedTargetFixture::new("unhashed_failed");
    fixture.compile(
        "dddddddddddddddd",
        "dep-lib-answer",
        "incremental/answer-1other",
    );
    fixture.wait_for_a_later_time();
    let reported = SharedTargetFixture::unhashed_crate_compiled(1, None);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile(
            "cccccccccccccccc",
            "dep-lib-answer",
            "incremental/answer-1used",
        );
        fixture.start_program(SharedTargetFixture::FIRST);
    });
    fixture.compile(
        "eeeeeeeeeeeeeeee",
        "dep-lib-answer",
        "incremental/answer-1later",
    );
    let reported = SharedTargetFixture::fresh_unhashed_crate(None);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-1used", "cccccccccccccccc"]
    );
}

#[test]
fn a_crate_without_a_hash_that_no_source_names_claims_no_unit_of_its_package() {
    let fixture = SharedTargetFixture::new("unhashed_unknown");
    fixture.write(".fingerprint/answer-cccccccccccccccc/unknown");
    fixture.write(".fingerprint/answer-dddddddddddddddd/unknown");
    let reported = SharedTargetFixture::fresh_unhashed_crate(None);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert!(
        fixture
            .recorded_names(SharedTargetFixture::FIRST)
            .is_empty()
    );
}

#[test]
fn a_debug_program_keeps_no_release_output_of_a_crate_with_the_same_hash() {
    let fixture = SharedTargetFixture::new("same_hash");
    let release = "../release/.fingerprint/answer-cccccccccccccccc";
    fixture.write("../release/.cargo-lock");
    fixture.write_long_ago(release);
    fixture.write_long_ago(".fingerprint/answer-cccccccccccccccc");
    fixture.record(
        SharedTargetFixture::FIRST,
        &fixture.root,
        &["cccccccccccccccc"],
    );
    fixture.sweep();
    assert!(!fixture.output(release).exists());
    assert!(
        fixture
            .output(".fingerprint/answer-cccccccccccccccc")
            .exists()
    );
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

#[test]
fn crates_without_a_hash_that_link_each_other_end_the_search() {
    let fixture = SharedTargetFixture::new("unhashed_cycle");
    fixture.compile("cccccccccccccccc", "dep-lib-answer", "incremental/other-1");
    fixture.compile("dddddddddddddddd", "dep-lib-answer", "incremental/other-1");
    fixture.link("hashed", "ffffffffffffffff", "cccccccccccccccc");
    fixture.link("answer", "cccccccccccccccc", "dddddddddddddddd");
    fixture.link("answer", "dddddddddddddddd", "cccccccccccccccc");
    let mut reported = SharedTargetFixture::fresh_unhashed_crate(None);
    reported
        .units
        .hashed
        .other
        .insert("ffffffffffffffff".to_string());
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["cccccccccccccccc", "dddddddddddddddd", "ffffffffffffffff"]
    );
}

#[test]
fn a_record_names_no_data_for_a_crate_that_is_no_path_crate() {
    let fixture = SharedTargetFixture::new("data_registry");
    let mut reported = SharedTargetFixture::path_crate(&["cccccccccccccccc"]);
    reported.units.path_packages = BTreeSet::from(["shapes".to_string()]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile("cccccccccccccccc", "dep-lib-answer", "incremental/answer-1");
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["cccccccccccccccc"]
    );
}

#[test]
fn a_gone_project_leaves_no_record_once_its_crates_are_gone() {
    let fixture = SharedTargetFixture::new("gone_crates");
    let directory = fixture.directory_of(SharedTargetFixture::FIRST);
    fixture.record(
        SharedTargetFixture::FIRST,
        &directory,
        &["cccccccccccccccc"],
    );
    fixture.sweep();
    let records = ProgramRecords::under(&fixture.target()).newest_first();
    assert!(records.is_empty());
}

#[test]
fn a_failed_build_that_adds_to_its_incremental_data_is_a_reason_to_sweep() {
    let fixture = SharedTargetFixture::new("mark_data");
    fixture.build_with_path_crate(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    fixture.sweep_all_there_is();
    fixture.hide_old_output();
    fixture.write(&format!(
        "{}/work-products.bin",
        SharedTargetFixture::INCREMENTAL_DATA
    ));
    fixture.sweep();
    assert!(!fixture.holds_hidden_output());
}

#[test]
fn an_unchanged_build_keeps_the_data_of_its_last_record_without_a_new_search() {
    let fixture = SharedTargetFixture::new("no_new_search");
    let own = "cccccccccccccccc";
    let library = format!("deps/libanswer-{own}.rlib");
    fixture.compile_at_once_with(own, "dep-lib-answer", "incremental/answer-1other");
    fixture.write_text(&library, "1own-object");
    let first = SharedTargetFixture::fresh_path_crate(own);
    fixture.record_build(SharedTargetFixture::FIRST, first, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-1own", own]
    );
    fixture.write_text(&library, "1other-object");
    let unchanged = SharedTargetFixture::fresh_path_crate(own);
    fixture.record_build(SharedTargetFixture::FIRST, unchanged, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-1own", own]
    );
    let compiled = SharedTargetFixture::path_crate(&[own]);
    fixture.record_build(SharedTargetFixture::FIRST, compiled, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-1other", own]
    );
}

#[test]
fn an_unchanged_build_keeps_the_data_of_a_crate_without_a_hash() {
    let fixture = SharedTargetFixture::new("no_new_search_unhashed");
    let own = "cccccccccccccccc";
    let library = format!("build/answer-{own}/libanswer.so");
    fixture.compile_at_once_with(own, "dep-lib-answer", "incremental/answer-1other");
    fixture.write_text(&library, "1own-object");
    fixture.link("program", SharedTargetFixture::FIRST_UNIT, own);
    let built =
        fixture.write_copied_program(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    for object in ["1own-object", "1other-object"] {
        fixture.write_text(&library, object);
        let fresh = SharedTargetFixture::fresh_unhashed_crate(Some(built.clone()));
        fixture.record_build(SharedTargetFixture::FIRST, fresh, || {});
        assert_eq!(
            fixture.recorded_names(SharedTargetFixture::FIRST),
            ["answer-1own", own]
        );
    }
}

#[test]
fn a_failed_build_replaces_the_data_of_a_crate_that_it_compiled_with_other_settings() {
    let fixture = SharedTargetFixture::new("failed_settings");
    fixture.build_with_path_crate(SharedTargetFixture::FIRST, SharedTargetFixture::FIRST_UNIT);
    let unit = SharedTargetFixture::DEPENDENCY_UNIT;
    let mut failed = SharedTargetFixture::path_crate(&[unit]);
    failed.built = None;
    fixture.record_build(SharedTargetFixture::FIRST, failed, || {
        fixture.compile(unit, "dep-lib-answer", "incremental/answer-1other");
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-1other", unit]
    );
}

#[test]
fn an_unchanged_build_keeps_the_recorded_unit_of_a_crate_that_nothing_links() {
    let fixture = SharedTargetFixture::new("unhashed_recorded");
    let compiled = SharedTargetFixture::unhashed_crate_compiled(1, None);
    fixture.record_build(SharedTargetFixture::FIRST, compiled, || {
        fixture.compile_two_copies();
        fixture.start_program(SharedTargetFixture::FIRST);
    });
    let unchanged = SharedTargetFixture::fresh_unhashed_crate(Some(PathBuf::from("app")));
    fixture.record_build(SharedTargetFixture::FIRST, unchanged, || {});
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_record_names_no_unit_of_another_package_whose_crate_has_the_same_name() {
    let fixture = SharedTargetFixture::new("unhashed_same_crate_name");
    let mut reported = SharedTargetFixture::unhashed_crate_compiled(1, None);
    reported
        .units
        .unhashed_crates
        .insert(UnhashedCrate::new("shapes", "answer"), 0);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile(
            "cccccccccccccccc",
            "dep-lib-answer",
            SharedTargetFixture::INCREMENTAL_DATA,
        );
        fixture.start_crate("shapes", "dddddddddddddddd", "dep-lib-answer");
        fixture.start_program(SharedTargetFixture::FIRST);
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_record_names_no_unit_of_another_crate_of_the_same_package() {
    let fixture = SharedTargetFixture::new("unhashed_other_crate");
    let reported = SharedTargetFixture::unhashed_crate_compiled(1, None);
    let build_script = "dep-build-script-build-script-build";
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.compile(
            "cccccccccccccccc",
            "dep-lib-answer",
            SharedTargetFixture::INCREMENTAL_DATA,
        );
        fixture.start_crate("answer", "dddddddddddddddd", build_script);
        fixture.start_program(SharedTargetFixture::FIRST);
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}

#[test]
fn a_crate_that_did_not_finish_keeps_its_data_when_a_crate_of_another_name_starts() {
    let fixture = SharedTargetFixture::new("unfinished_beside_other");
    let reported = SharedTargetFixture::path_crate(&["cccccccccccccccc"]);
    fixture.record_build(SharedTargetFixture::FIRST, reported, || {
        fixture.start_crate("answer", "cccccccccccccccc", "dep-lib-answer");
        fixture.start_crate("shapes", "dddddddddddddddd", "dep-lib-shapes");
        fixture.write("incremental/answer-0gqmmxg59a61m/dep-graph.bin");
    });
    assert_eq!(
        fixture.recorded_names(SharedTargetFixture::FIRST),
        ["answer-0gqmmxg59a61m", "cccccccccccccccc"]
    );
}
