use std::collections::BTreeSet;
use std::path::Path;

use crate::changed_function::ChangedFunction;
use crate::changed_lines::ChangedLines;
use crate::complexity_limit::ComplexityLimit;
use crate::crap::ScoredFunction;
use crate::crap_forecast::CrapForecast;
use crate::failure::TaskFailure;
use crate::functions::{SourceFunction, SourceTree};
use crate::gate::QualityGate;
use crate::lcov::LcovReport;
use crate::test_selection::{TestRun, TestSelection};
use crate::workspace::CargoWorkspace;

pub struct ChangedFunctions {
    functions: Vec<SourceFunction>,
}

impl ChangedFunctions {
    pub fn find(root: &Path, changed: &ChangedLines) -> Result<Self, TaskFailure> {
        let directories = CargoWorkspace::read(root)?.source_directories();
        let functions = SourceTree::new(root, directories).functions()?;
        Ok(Self::among(functions, changed))
    }

    fn among(functions: Vec<SourceFunction>, changed: &ChangedLines) -> Self {
        let functions = functions
            .into_iter()
            .filter(|function| changed.touches(&function.file, function.lines))
            .collect();
        Self { functions }
    }

    pub fn complexity_limit(self) -> ComplexityLimit {
        ComplexityLimit::new(QualityGate::MAXIMUM_CRAP, self.functions)
    }

    pub fn test_runs(&self, also: &[TestRun]) -> Vec<TestRun> {
        if self.functions.is_empty() {
            return Vec::new();
        }
        let files: BTreeSet<&str> = self
            .functions
            .iter()
            .map(|function| function.file.as_str())
            .collect();
        let mut runs = TestSelection::runs(files.into_iter());
        runs.extend(also.iter().cloned());
        runs.into_iter().collect()
    }

    pub fn forecast(self, report: &LcovReport) -> CrapForecast {
        let functions = self
            .functions
            .into_iter()
            .map(|function| Self::score(function, report))
            .collect();
        CrapForecast::new(QualityGate::MAXIMUM_CRAP, functions)
    }

    fn score(function: SourceFunction, report: &LcovReport) -> ChangedFunction {
        let missed = report.missed_within(&function.file, function.lines);
        let broader = TestSelection::broader_run(&function.file);
        let coverage = report.within(&function.file, function.lines);
        ChangedFunction::new(ScoredFunction::new(function, coverage), missed, broader)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::ChangedFunctions;
    use crate::changed_lines::ChangedLines;
    use crate::checks::Check;
    use crate::fork_point::ForkPoint;
    use crate::functions::{LineSpan, SourceFunction};
    use crate::gate::QualityGate;
    use crate::git::Git;
    use crate::lcov::LcovReport;
    use crate::temporary_repository::TemporaryRepository;
    use crate::test_selection::TestRun;

    struct ChangeCase;

    impl ChangeCase {
        const DIFF: &str = "+++ b/src/emit/a.rs\n@@ -5 +5 @@\n";

        fn function(file: &str, first: usize, last: usize) -> SourceFunction {
            SourceFunction {
                file: file.to_string(),
                name: "area".to_string(),
                lines: LineSpan { first, last },
                complexity: 9,
            }
        }

        fn changed(functions: Vec<SourceFunction>) -> ChangedFunctions {
            ChangedFunctions::among(functions, &ChangedLines::parse(Self::DIFF))
        }

        fn runs(functions: Vec<SourceFunction>) -> Vec<String> {
            let also = [TestRun::parse("--test cli fmt")];
            Self::changed(functions)
                .test_runs(&also)
                .iter()
                .map(TestRun::to_string)
                .collect()
        }
    }

    #[test]
    fn a_function_the_diff_touches_selects_its_tests_and_the_extra_runs() {
        assert_eq!(
            ChangeCase::runs(vec![ChangeCase::function("src/emit/a.rs", 1, 9)]),
            [
                "--manifest-path Cargo.toml --lib emit::a",
                "--test cli fmt",
                "--test stages emit_fixtures"
            ]
        );
    }

    #[test]
    fn functions_the_diff_misses_run_nothing() {
        let untouched = vec![
            ChangeCase::function("src/emit/a.rs", 6, 9),
            ChangeCase::function("src/emit/b.rs", 1, 9),
        ];
        assert!(ChangeCase::runs(untouched).is_empty());
    }

    #[test]
    fn the_forecast_scores_each_changed_function() {
        let changed = ChangeCase::changed(vec![ChangeCase::function("src/emit/a.rs", 1, 9)]);
        let report = LcovReport::parse("SF:/work/src/emit/a.rs\nDA:5,1\n", Path::new("/work"));
        assert!(
            changed
                .forecast(&report)
                .summary()
                .starts_with("1 changed functions")
        );
    }

    struct ChangedBranch {
        repository: TemporaryRepository,
    }

    impl ChangedBranch {
        const SOURCE: &str = "src/lib.rs";
        const TOOLING_SOURCE: &str = "xtask/src/main.rs";
        const PATHS_AT_LIMIT: usize = QualityGate::MAXIMUM_CRAP as usize;
        const PATHS_OVER_LIMIT: usize = Self::PATHS_AT_LIMIT + 1;

        fn forked_with(name: &str, source: &str) -> Self {
            let repository = TemporaryRepository::with_package(name);
            repository.write(
                "Cargo.toml",
                "[workspace]\nmembers = [\"xtask\"]\n\n[package]\nname = \"shapes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            );
            repository.write(
                "xtask/Cargo.toml",
                "[package]\nname = \"xtask\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            );
            repository.write(Self::SOURCE, source);
            repository.commit_all();
            Self { repository }
        }

        fn function(name: &str, paths: usize) -> String {
            let branches = "    if true {}\n".repeat(paths - 1);
            format!("fn {name}() {{\n{branches}}}\n")
        }

        fn refusals_after_writing(&self, file: &str, text: &str) -> String {
            self.repository.write(file, text);
            let root = self.repository.root();
            let head = ForkPoint::resolve(&Git::new(root), "HEAD").expect("HEAD resolves");
            let changed = ChangedLines::since(root, &head).expect("git diff runs");
            ChangedFunctions::find(root, &changed)
                .expect("the sources read")
                .complexity_limit()
                .details()
        }
    }

    #[test]
    fn a_changed_function_just_over_the_gate_limit_is_refused() {
        let branch = ChangedBranch::forked_with("complexity-over", "");
        let source = ChangedBranch::function("area", ChangedBranch::PATHS_OVER_LIMIT);
        let refusals = branch.refusals_after_writing(ChangedBranch::SOURCE, &source);
        assert!(
            refusals
                .starts_with("  src/lib.rs:1 area has a complexity of 9, over the CRAP limit of 8"),
            "{refusals}"
        );
    }

    #[test]
    fn a_changed_function_at_the_gate_limit_passes() {
        let branch = ChangedBranch::forked_with("complexity-at", "");
        let source = ChangedBranch::function("area", ChangedBranch::PATHS_AT_LIMIT);
        assert_eq!(
            branch.refusals_after_writing(ChangedBranch::SOURCE, &source),
            ""
        );
    }

    #[test]
    fn an_unchanged_function_over_the_limit_passes() {
        let unchanged = ChangedBranch::function("area", ChangedBranch::PATHS_OVER_LIMIT);
        let branch = ChangedBranch::forked_with("complexity-unchanged", &unchanged);
        let source = format!("{unchanged}\n{}", ChangedBranch::function("depth", 1));
        assert_eq!(
            branch.refusals_after_writing(ChangedBranch::SOURCE, &source),
            ""
        );
    }

    #[test]
    fn a_changed_test_function_that_the_gate_ignores_passes() {
        let branch = ChangedBranch::forked_with("complexity-test-code", "");
        let helper = ChangedBranch::function("helper", ChangedBranch::PATHS_OVER_LIMIT);
        let source = format!("#[cfg(test)]\nmod tests {{\n{helper}}}\n");
        assert_eq!(
            branch.refusals_after_writing(ChangedBranch::SOURCE, &source),
            ""
        );
    }

    #[test]
    fn a_changed_tooling_function_that_the_gate_ignores_passes() {
        let branch = ChangedBranch::forked_with("complexity-tooling", "");
        let source = ChangedBranch::function("main", ChangedBranch::PATHS_OVER_LIMIT);
        assert_eq!(
            branch.refusals_after_writing(ChangedBranch::TOOLING_SOURCE, &source),
            ""
        );
    }
}
