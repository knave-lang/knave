use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::output_name::OutputName;
use super::reported_units::ReportedUnits;
use super::unhashed_crate::UnhashedCrate;

pub struct UnitCollector<'r> {
    shared_root: Option<&'r Path>,
    units: ReportedUnits,
}

impl<'r> UnitCollector<'r> {
    const PATH_PACKAGE_PREFIX: &'static str = "path+";

    pub fn new(shared_root: Option<&'r Path>) -> Self {
        Self {
            shared_root,
            units: ReportedUnits::default(),
        }
    }

    pub fn units(&self) -> &ReportedUnits {
        &self.units
    }

    pub fn add_crate(&mut self, record: &Value) {
        let files = record["filenames"].as_array().into_iter().flatten();
        let shared: Vec<&Path> = files.filter_map(|file| self.shared_path(file)).collect();
        if shared.is_empty() {
            return;
        }
        let hashes: BTreeSet<String> = shared
            .into_iter()
            .filter_map(OutputName::unit_of)
            .map(str::to_string)
            .collect();
        if hashes.is_empty() {
            self.add_unhashed_crate(record);
        }
        if Self::is_path_crate(record) {
            self.units.path_packages.extend(Self::package_name(record));
        }
        if Self::is_fresh(record) {
            self.units.hashed.fresh.extend(hashes);
        } else {
            self.units.hashed.other.extend(hashes);
        }
    }

    pub fn add_build_script_run(&mut self, record: &Value) {
        let output = self.shared_path(&record["out_dir"]);
        self.units
            .hashed
            .other
            .extend(output.and_then(OutputName::unit_of).map(str::to_string));
    }

    fn add_unhashed_crate(&mut self, record: &Value) {
        let target = record["target"]["name"].as_str();
        if let Some((package, target)) = Self::package_name(record).zip(target) {
            let unhashed_crate = UnhashedCrate::new(&package, target);
            let times_compiled = self
                .units
                .unhashed_crates
                .entry(unhashed_crate)
                .or_default();
            *times_compiled += usize::from(!Self::is_fresh(record));
        }
    }

    fn shared_path<'p>(&self, path: &'p Value) -> Option<&'p Path> {
        Path::new(path.as_str()?)
            .strip_prefix(self.shared_root?)
            .ok()
    }

    fn is_fresh(record: &Value) -> bool {
        record["fresh"].as_bool() == Some(true)
    }

    fn is_path_crate(record: &Value) -> bool {
        record["package_id"]
            .as_str()
            .is_some_and(|id| id.starts_with(Self::PATH_PACKAGE_PREFIX))
    }

    fn package_name(record: &Value) -> Option<String> {
        let (location, version) = record["package_id"].as_str()?.rsplit_once('#')?;
        let name = match version.split_once('@') {
            Some((name, _)) => name,
            None => location.rsplit('/').next()?,
        };
        Some(name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{ReportedUnits, UnhashedCrate, UnitCollector};

    struct CollectorFixture;

    impl CollectorFixture {
        const ROOT: &str = "/cache-0123456789abcdef/target";
        const CRATE_IN_A_USER_DIRECTORY: &str = r#"{"package_id":"path+file:///work/answer#0.1.0","target":{"name":"answer"},"filenames":["/user-build/debug/deps/libanswer-cccccccccccccccc.rlib"]}"#;
        const HASHED_CRATE: &str = r#"{"package_id":"registry+https://github.com/rust-lang/crates.io-index#fake-json@1.0.0","target":{"name":"fake_json"},"filenames":["/cache-0123456789abcdef/target/debug/deps/libfake_json-aaaaaaaaaaaaaaaa.rlib","/cache-0123456789abcdef/target/debug/deps/libfake_json-aaaaaaaaaaaaaaaa.rmeta"]}"#;
        const UNHASHED_CRATE: &str = r#"{"package_id":"path+file:///work/answer#0.1.0","target":{"name":"answer"},"filenames":["/cache-0123456789abcdef/target/debug/deps/libanswer.so","/cache-0123456789abcdef/target/debug/deps/libanswer.rlib"],"fresh":false}"#;
        const UNHASHED_RENAMED_CRATE: &str = r#"{"package_id":"path+file:///work/folder#fake-shapes@0.1.0","target":{"name":"shapes"},"filenames":["/cache-0123456789abcdef/target/debug/deps/libshapes.so"],"fresh":true}"#;
        const BUILD_SCRIPT_RUN: &str = r#"{"package_id":"path+file:///work/answer#0.1.0","out_dir":"/cache-0123456789abcdef/target/debug/build/answer-bbbbbbbbbbbbbbbb/out"}"#;

        fn units_of_crates(records: &[&str]) -> ReportedUnits {
            let mut collector = UnitCollector::new(Some(Path::new(Self::ROOT)));
            for record in records {
                collector.add_crate(&serde_json::from_str(record).expect("the record is JSON"));
            }
            collector.units
        }
    }

    #[test]
    fn a_crate_goes_by_the_hash_of_its_files() {
        let units = CollectorFixture::units_of_crates(&[CollectorFixture::HASHED_CRATE]);
        assert_eq!(units.hashed.other, ["aaaaaaaaaaaaaaaa".to_string()].into());
        assert!(units.unhashed_crates.is_empty());
    }

    #[test]
    fn a_crate_that_the_run_did_not_compile_goes_as_fresh() {
        let record =
            CollectorFixture::HASHED_CRATE.replace("\"target\"", "\"fresh\":true,\"target\"");
        let units = CollectorFixture::units_of_crates(&[&record]);
        assert_eq!(units.hashed.fresh, ["aaaaaaaaaaaaaaaa".to_string()].into());
        assert!(units.hashed.other.is_empty());
    }

    #[test]
    fn a_build_script_run_goes_by_the_hash_of_its_directory() {
        let mut collector = UnitCollector::new(Some(Path::new(CollectorFixture::ROOT)));
        let record = serde_json::from_str(CollectorFixture::BUILD_SCRIPT_RUN);
        collector.add_build_script_run(&record.expect("the record is JSON"));
        assert_eq!(
            collector.units().hashed.other,
            ["bbbbbbbbbbbbbbbb".to_string()].into()
        );
    }

    #[test]
    fn a_crate_without_a_hash_goes_with_the_times_that_the_run_compiled_it() {
        let units = CollectorFixture::units_of_crates(&[
            CollectorFixture::UNHASHED_CRATE,
            CollectorFixture::UNHASHED_RENAMED_CRATE,
        ]);
        assert!(units.hashed.other.is_empty());
        assert_eq!(
            units.unhashed_crates,
            [
                (UnhashedCrate::new("answer", "answer"), 1),
                (UnhashedCrate::new("fake-shapes", "shapes"), 0)
            ]
            .into()
        );
    }

    #[test]
    fn only_a_path_crate_names_its_package() {
        let units = CollectorFixture::units_of_crates(&[
            CollectorFixture::HASHED_CRATE,
            CollectorFixture::UNHASHED_CRATE,
        ]);
        assert_eq!(units.path_packages, ["answer".to_string()].into());
    }

    #[test]
    fn a_crate_that_cargo_built_outside_the_shared_target_is_left_out() {
        let units =
            CollectorFixture::units_of_crates(&[CollectorFixture::CRATE_IN_A_USER_DIRECTORY]);
        assert!(units.hashed.other.is_empty());
        assert!(units.unhashed_crates.is_empty());
        assert!(units.path_packages.is_empty());
    }
}
