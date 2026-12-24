use std::path::Path;

use crate::census::Census;
use crate::failure::TaskFailure;
use crate::production_sources::ProductionSources;
use crate::ratchet::{Counts, Limit, Measurement, Unit};
use crate::source_file::SourceFile;
use crate::test_line_counter::TestLineCounter;
use crate::test_sources::TestSources;

pub struct TestLineCensus;

impl TestLineCensus {
    const MAXIMUM_TEST_LINES: usize = 500;
    const LIMIT: Limit = Limit {
        name: "test_lines",
        maximum: Self::MAXIMUM_TEST_LINES,
        subjects: "Rust files",
        unit: Unit::new("test line", "test lines"),
        advice: "Split the tests by what they test.",
    };

    fn count_lines(crate_sources: &[SourceFile], test_sources: &[SourceFile]) -> Counts {
        let counter = TestLineCounter::new(crate_sources);
        let in_crates = crate_sources
            .iter()
            .map(|source| (source, counter.count(source)));
        let in_test_directories = test_sources
            .iter()
            .map(|source| (source, source.line_count()));
        in_crates
            .chain(in_test_directories)
            .map(|(source, count)| (source.relative().to_string(), count))
            .collect()
    }
}

impl Census for TestLineCensus {
    fn measure(&self, root: &Path) -> Result<Vec<Measurement>, TaskFailure> {
        let crate_sources = ProductionSources::new(root).files()?;
        let test_sources = TestSources::new(root).files()?;
        Ok(vec![Measurement {
            limit: Self::LIMIT,
            counts: Self::count_lines(&crate_sources, &test_sources),
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::TestLineCensus;
    use crate::census::Census;
    use crate::fork_point::ForkPoint;
    use crate::git::Git;
    use crate::ratchet::Counts;
    use crate::ratchet_gate::RatchetGate;
    use crate::temporary_repository::TemporaryRepository;

    struct TestedPackage {
        repository: TemporaryRepository,
    }

    impl TestedPackage {
        const TEST_FILE: &str = "tests/area.rs";

        fn new(name: &str) -> Self {
            Self {
                repository: TemporaryRepository::with_package(name),
            }
        }

        fn with_test_lines(name: &str, lines: usize) -> Self {
            let package = Self::new(name);
            package.write_test_lines(lines);
            package.repository.commit_all();
            package
        }

        fn write_test_lines(&self, lines: usize) {
            self.repository
                .write(Self::TEST_FILE, &"// area\n".repeat(lines));
        }

        fn counts(&self) -> Counts {
            TestLineCensus
                .measure(self.repository.root())
                .expect("the package measures")
                .remove(0)
                .counts
        }

        fn refusals(&self) -> String {
            let root = self.repository.root();
            let fork_point =
                ForkPoint::resolve(&Git::new(root), "HEAD").expect("the base resolves");
            RatchetGate::new(root, fork_point)
                .checks(&[&TestLineCensus])
                .expect("the gate measures")
                .iter()
                .map(|check| check.details())
                .collect()
        }
    }

    #[test]
    fn the_test_line_limit_is_500() {
        assert_eq!(TestLineCensus::LIMIT.maximum, 500);
    }

    #[test]
    fn a_file_under_tests_counts_every_line() {
        let package = TestedPackage::new("test-lines-directory");
        package.repository.write(
            "tests/area.rs",
            "#[cfg(unix)]\nmod unix {}\n\nfn helper() {}\n",
        );
        assert_eq!(package.counts()["tests/area.rs"], 4);
    }

    #[test]
    fn the_file_of_a_test_module_counts_every_line() {
        let package = TestedPackage::new("test-lines-module");
        package
            .repository
            .write("src/lib.rs", "#[cfg(test)]\nmod sample;\nmod kept;\n");
        package
            .repository
            .write("src/sample.rs", "fn first() {}\n\nfn second() {}\n");
        package.repository.write("src/kept.rs", "fn area() {}\n");
        let counts = package.counts();
        assert_eq!(counts["src/lib.rs"], 2);
        assert_eq!(counts["src/sample.rs"], 3);
        assert_eq!(counts["src/kept.rs"], 0);
    }

    #[test]
    fn a_file_compiled_only_for_tests_counts_every_line() {
        let package = TestedPackage::new("test-lines-file");
        package
            .repository
            .write("src/lib.rs", "#![cfg(test)]\n\nfn helper() {}\n");
        assert_eq!(package.counts()["src/lib.rs"], 3);
    }

    #[test]
    fn a_test_module_inside_a_production_file_counts_its_own_lines() {
        let package = TestedPackage::new("test-lines-inline");
        package.repository.write(
            "src/lib.rs",
            "fn area() {}\n\n#[cfg(test)]\nmod tests {\n    fn helper() {}\n}\n",
        );
        assert_eq!(package.counts()["src/lib.rs"], 4);
    }

    #[test]
    fn a_new_file_over_the_limit_is_refused() {
        let package = TestedPackage::new("test-lines-new");
        package.repository.commit_all();
        package.write_test_lines(501);
        assert_eq!(
            package.refusals(),
            "  tests/area.rs has 501 test lines, over the limit of 500, and did not exist at the base. Split the tests by what they test. If the project owner approves the rise, add this trailer to a commit of the branch:\n    Rise-Accepted: test_lines tests/area.rs\n"
        );
    }

    #[test]
    fn a_file_over_the_limit_that_grows_is_refused() {
        let package = TestedPackage::with_test_lines("test-lines-grown", 501);
        package.write_test_lines(502);
        let refusals = package.refusals();
        assert!(
            refusals.starts_with("  tests/area.rs has 502 test lines, over the limit of 500, and 501 at the base. Split the tests by what they test."),
            "{refusals}"
        );
    }

    #[test]
    fn a_file_over_the_limit_that_does_not_grow_passes() {
        let package = TestedPackage::with_test_lines("test-lines-kept", 502);
        assert_eq!(package.refusals(), "");
        package.write_test_lines(501);
        assert_eq!(package.refusals(), "");
    }
}
