use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::checks::{BadgeFreshness, Check, CleanEmittedRust, CoverageFloor, CrapLimit};
use crate::crap::ScoredFunction;
use crate::emitted_lints::{EmittedLints, LintedProgram};
use crate::failure::TaskFailure;
use crate::fork_point::ForkPoint;
use crate::functions::{SourceFunction, SourceTree};
use crate::instrumented_tests::InstrumentedTests;
use crate::language::LanguageSource;
use crate::lcov::LcovReport;
use crate::limit_guard::LimitGuard;
use crate::verdict::Verdict;
use crate::workspace::CargoWorkspace;

pub struct QualityGate {
    root: PathBuf,
}

struct CoverageEvidence {
    report: LcovReport,
    functions: Vec<SourceFunction>,
    readme: String,
}

impl QualityGate {
    pub const FILE: &str = "xtask/src/gate.rs";
    const MINIMUM_LINE_COVERAGE: f64 = 99.0;
    pub const MAXIMUM_CRAP: f64 = 8.0;
    const README: &str = "README.md";

    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    pub fn run(&self, fork_point: &ForkPoint) -> Result<ExitCode, TaskFailure> {
        let limits = self.limit_guard(fork_point)?;
        let (evidence, linted) = self.measure_everything()?;
        Ok(Self::judge(
            evidence,
            &[&limits, &CleanEmittedRust::new(linted)],
        ))
    }

    pub fn run_on_shards(&self, fork_point: &ForkPoint) -> Result<ExitCode, TaskFailure> {
        let limits = self.limit_guard(fork_point)?;
        let report = InstrumentedTests::new(&self.root).merge_shards()?;
        Ok(Self::judge(self.evidence(report)?, &[&limits]))
    }

    pub fn run_emitted_lints(&self) -> Result<ExitCode, TaskFailure> {
        let linted = self.lint_emitted_programs()?;
        Ok(Verdict::announce(&[&CleanEmittedRust::new(linted)]))
    }

    fn limit_guard(&self, fork_point: &ForkPoint) -> Result<LimitGuard, TaskFailure> {
        LimitGuard::compare(&self.root, fork_point, Self::FILE)
    }

    fn measure_everything(&self) -> Result<(CoverageEvidence, Vec<LintedProgram>), TaskFailure> {
        let report = InstrumentedTests::new(&self.root).run()?;
        let evidence = self.evidence(report)?;
        let linted = self.lint_emitted_programs()?;
        Ok((evidence, linted))
    }

    fn lint_emitted_programs(&self) -> Result<Vec<LintedProgram>, TaskFailure> {
        let workspace = CargoWorkspace::read(&self.root)?;
        let extension = LanguageSource::find(&workspace)?.extension()?;
        EmittedLints::new(&self.root, &extension).run()
    }

    fn evidence(&self, report: LcovReport) -> Result<CoverageEvidence, TaskFailure> {
        let directories = CargoWorkspace::read(&self.root)?.source_directories();
        let functions = SourceTree::new(&self.root, directories).functions()?;
        let readme_path = self.root.join(Self::README);
        let readme = fs::read_to_string(&readme_path)
            .map_err(|error| TaskFailure::unreadable(&readme_path, error))?;
        Ok(CoverageEvidence {
            report,
            functions,
            readme,
        })
    }

    fn judge(evidence: CoverageEvidence, further_checks: &[&dyn Check]) -> ExitCode {
        let coverage = evidence.report.total();
        let scored = Self::score(evidence.functions, &evidence.report);
        let floor = CoverageFloor::new(Self::MINIMUM_LINE_COVERAGE, &evidence.report);
        let crap = CrapLimit::new(Self::MAXIMUM_CRAP, scored);
        let badge = BadgeFreshness::new(&evidence.readme, coverage);
        let coverage_checks: [&dyn Check; 3] = [&floor, &crap, &badge];
        Verdict::announce(&[&coverage_checks[..], further_checks].concat())
    }

    fn score(functions: Vec<SourceFunction>, report: &LcovReport) -> Vec<ScoredFunction> {
        functions
            .into_iter()
            .map(|function| {
                let coverage = report.within(&function.file, function.lines);
                ScoredFunction::new(function, coverage)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::ExitCode;

    use clap::ValueEnum;

    use super::{CoverageEvidence, QualityGate};
    use crate::badge::CoverageBadge;
    use crate::checks::Check;
    use crate::fork_point::ForkPoint;
    use crate::git::Git;
    use crate::lcov::LcovReport;
    use crate::temporary_repository::TemporaryRepository;
    use crate::test_shard::TestShard;

    struct FixedCheck {
        passes: bool,
    }

    impl Check for FixedCheck {
        fn passes(&self) -> bool {
            self.passes
        }

        fn summary(&self) -> String {
            "a fixed check".to_string()
        }

        fn details(&self) -> String {
            String::new()
        }
    }

    struct CoveredEvidence;

    impl CoveredEvidence {
        const REPORT: &str = "SF:/work/src/a.rs\nDA:1,1\nend_of_record\n";

        fn gathered() -> CoverageEvidence {
            CoverageEvidence {
                report: Self::report(),
                functions: Vec::new(),
                readme: Self::readme(),
            }
        }

        fn readme() -> String {
            CoverageBadge::expected(Self::report().total())
        }

        fn report() -> LcovReport {
            LcovReport::parse(Self::REPORT, Path::new("/work"))
        }
    }

    struct CoveredBranch {
        repository: TemporaryRepository,
    }

    impl CoveredBranch {
        const BASE_LIMITS: &str = "const MINIMUM_LINE_COVERAGE: f64 = 99.0;\n";

        fn forked(name: &str) -> Self {
            let repository = TemporaryRepository::initialized(name);
            repository.write(
                "Cargo.toml",
                "[package]\nname = \"shapes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            );
            repository.write("src/lib.rs", "");
            repository.write(QualityGate::README, &CoveredEvidence::readme());
            repository.write(QualityGate::FILE, Self::BASE_LIMITS);
            repository.commit_all();
            for shard in TestShard::value_variants() {
                let report = format!("target/coverage/shards/{}", shard.report_file());
                repository.write(&report, CoveredEvidence::REPORT);
            }
            Self { repository }
        }

        fn verdict(&self) -> ExitCode {
            let root = self.repository.root();
            let fork_point = ForkPoint::resolve(&Git::new(root), "HEAD").expect("HEAD resolves");
            QualityGate::new(root)
                .run_on_shards(&fork_point)
                .expect("the gate measures")
        }
    }

    #[test]
    fn covered_shards_pass_with_unchanged_limits() {
        let branch = CoveredBranch::forked("coverage-gate-unchanged");
        assert_eq!(branch.verdict(), ExitCode::SUCCESS);
    }

    #[test]
    fn covered_shards_fail_with_a_lowered_floor() {
        let branch = CoveredBranch::forked("coverage-gate-lowered");
        let lowered = CoveredBranch::BASE_LIMITS.replace("99", "98");
        branch.repository.write(QualityGate::FILE, &lowered);
        assert_eq!(branch.verdict(), ExitCode::FAILURE);
    }

    #[test]
    fn covered_evidence_passes_with_passing_further_checks() {
        let passing = FixedCheck { passes: true };
        let verdict = QualityGate::judge(CoveredEvidence::gathered(), &[&passing]);
        assert_eq!(verdict, ExitCode::SUCCESS);
    }

    #[test]
    fn a_failing_further_check_fails_the_gate() {
        let failing = FixedCheck { passes: false };
        let verdict = QualityGate::judge(CoveredEvidence::gathered(), &[&failing]);
        assert_eq!(verdict, ExitCode::FAILURE);
    }
}
