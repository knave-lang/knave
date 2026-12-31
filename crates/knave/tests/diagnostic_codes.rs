use std::fs;

use knave::diagnostic::Explanation;

struct DiagnosticCoverage {
    snapshots: String,
}

impl DiagnosticCoverage {
    const SNAPSHOT_DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots");

    fn load() -> Self {
        let snapshots = fs::read_dir(Self::SNAPSHOT_DIRECTORY)
            .expect("the snapshot directory is readable")
            .map(|entry| fs::read_to_string(entry.expect("snapshots are listable").path()))
            .collect::<Result<String, _>>()
            .expect("snapshots are readable");
        Self { snapshots }
    }

    fn codes_without_snapshot(&self) -> Vec<String> {
        Explanation::all()
            .map(|explanation| explanation.code().as_str().to_owned())
            .filter(|code| !self.snapshots.contains(&format!("[{code}]")))
            .collect()
    }
}

#[test]
fn every_diagnostic_code_has_a_snapshot() {
    let coverage = DiagnosticCoverage::load();
    assert!(Explanation::all().next().is_some());
    assert_eq!(coverage.codes_without_snapshot(), Vec::<String>::new());
}
