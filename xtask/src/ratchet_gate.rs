use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::census::Census;
use crate::checks::Check;
use crate::failure::TaskFailure;
use crate::fork_point::ForkPoint;
use crate::git::Git;
use crate::limit_approvals::LimitApprovals;
use crate::limit_guard::LimitGuard;
use crate::ratchet::{Comparison, Counts, Measurement, Ratchet};
use crate::renames::Renames;
use crate::revision_tree::RevisionTree;
use crate::rise_approvals::RiseApprovals;
use crate::verdict::Verdict;

pub struct RatchetGate {
    root: PathBuf,
    fork_point: ForkPoint,
}

impl RatchetGate {
    pub fn new(root: &Path, fork_point: ForkPoint) -> Self {
        Self {
            root: root.to_path_buf(),
            fork_point,
        }
    }

    pub fn run(&self, censuses: &[&dyn Census]) -> Result<ExitCode, TaskFailure> {
        let checks = self.checks(censuses)?;
        let checks: Vec<&dyn Check> = checks.iter().map(Box::as_ref).collect();
        Ok(Verdict::announce(&checks))
    }

    pub fn checks(&self, censuses: &[&dyn Census]) -> Result<Vec<Box<dyn Check>>, TaskFailure> {
        let comparison = self.comparison()?;
        let mut checks = Vec::new();
        for census in censuses {
            checks.extend(comparison.ratchets(*census)?);
        }
        checks.push(Box::new(comparison.limit_guard()?));
        Ok(checks)
    }

    fn comparison(&self) -> Result<BaseComparison<'_>, TaskFailure> {
        let git = Git::new(&self.root);
        Ok(BaseComparison {
            head_root: &self.root,
            rise_approvals: RiseApprovals::since(&git, self.fork_point.as_str())?,
            limit_approvals: LimitApprovals::since(&git, self.fork_point.as_str())?,
            renames: Renames::since(&git, self.fork_point.as_str())?,
            tree: RevisionTree::extract(&self.root, self.fork_point.as_str())?,
        })
    }
}

struct BaseComparison<'a> {
    head_root: &'a Path,
    tree: RevisionTree,
    rise_approvals: RiseApprovals,
    limit_approvals: LimitApprovals,
    renames: Renames,
}

impl BaseComparison<'_> {
    fn ratchets(&self, census: &dyn Census) -> Result<Vec<Box<dyn Check>>, TaskFailure> {
        let head = census.measure(self.head_root)?;
        let base = self.base_measurements(census)?;
        Ok(Self::compare(head, base)
            .into_iter()
            .map(|comparison| {
                Box::new(Ratchet::new(comparison, &self.rise_approvals)) as Box<dyn Check>
            })
            .collect())
    }

    fn base_measurements(&self, census: &dyn Census) -> Result<Vec<Measurement>, TaskFailure> {
        let measurements = census.measure(self.tree.root())?;
        Ok(measurements
            .into_iter()
            .map(|measurement| Measurement {
                counts: self.renames.carry(measurement.counts),
                ..measurement
            })
            .collect())
    }

    fn limit_guard(&self) -> Result<LimitGuard, TaskFailure> {
        LimitGuard::compare(self.head_root, &self.tree, &self.limit_approvals)
    }

    fn compare(head: Vec<Measurement>, base: Vec<Measurement>) -> Vec<Comparison> {
        let mut base_counts: BTreeMap<&str, Counts> = base
            .into_iter()
            .map(|measurement| (measurement.limit.name, measurement.counts))
            .collect();
        head.into_iter()
            .map(|measurement| Comparison {
                base: base_counts
                    .remove(measurement.limit.name)
                    .unwrap_or_default(),
                limit: measurement.limit,
                head: measurement.counts,
            })
            .collect()
    }
}

#[cfg(test)]
pub struct RatchetGateFixture;

#[cfg(test)]
impl RatchetGateFixture {
    pub fn refusals(root: &Path, census: &dyn Census) -> String {
        let fork_point = ForkPoint::resolve(&Git::new(root), "HEAD").expect("HEAD resolves");
        RatchetGate::new(root, fork_point)
            .checks(&[census])
            .expect("the gate measures")
            .iter()
            .map(|check| check.details())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{BaseComparison, RatchetGate, RatchetGateFixture};
    use crate::census::Census;
    use crate::design::DesignRules;
    use crate::failure::TaskFailure;
    use crate::fork_point::ForkPoint;
    use crate::git::Git;
    use crate::production_lines::ProductionLineCensus;
    use crate::ratchet::{Counts, Limit, Measurement};
    use crate::temporary_repository::TemporaryRepository;

    struct CountsFile;

    impl CountsFile {
        const PATH: &str = "counts.txt";
        const LIMITS: &str = "xtask/src/limits.rs";
    }

    impl Census for CountsFile {
        fn measure(&self, root: &Path) -> Result<Vec<Measurement>, TaskFailure> {
            let text = fs::read_to_string(root.join(Self::PATH)).unwrap_or_default();
            let counts = text
                .lines()
                .filter_map(|line| line.split_once(' '))
                .map(|(subject, count)| (subject.to_string(), count.parse().expect("a count")))
                .collect();
            Ok(vec![Measurement {
                limit: ProductionLineCensus::LIMIT,
                counts,
            }])
        }
    }

    struct Branch {
        repository: TemporaryRepository,
    }

    impl Branch {
        const BASE: &str = "base";
        const PULL_REQUEST: &str = "pull-request";
        const FIRST_PARENT: &str = "HEAD^1";

        fn forked_with(name: &str, counts: &str) -> Self {
            let repository = TemporaryRepository::initialized(name);
            repository.write(CountsFile::PATH, counts);
            repository.write(CountsFile::LIMITS, "const MAXIMUM_LINES: usize = 300;\n");
            repository.commit_all();
            repository.git(&["branch", Self::BASE]);
            Self { repository }
        }

        fn commit(&self, counts: &str, message: &str) {
            self.repository.write(CountsFile::PATH, counts);
            self.repository.commit_all_with_message(message);
        }

        fn advance_base(&self, counts: &str) {
            self.repository.git(&["checkout", "--quiet", Self::BASE]);
            self.commit(counts, "base");
            self.repository.git(&["checkout", "--quiet", "-"]);
        }

        fn merge_into_base(&self) {
            self.repository.git(&["branch", Self::PULL_REQUEST]);
            self.repository.git(&["checkout", "--quiet", Self::BASE]);
            self.repository.merge(Self::PULL_REQUEST);
        }

        fn details(&self) -> Vec<String> {
            self.details_against(Self::BASE)
        }

        fn details_against(&self, base: &str) -> Vec<String> {
            let fork_point = ForkPoint::resolve(&Git::new(self.repository.root()), base)
                .expect("the branch forks from the base");
            RatchetGate::new(self.repository.root(), fork_point)
                .checks(&[&CountsFile])
                .expect("the gate measures")
                .iter()
                .map(|check| check.details())
                .collect()
        }
    }

    #[test]
    fn a_rise_since_the_merge_base_is_refused() {
        let branch = Branch::forked_with("gate-rise", "src/a.rs 900\n");
        branch.commit("src/a.rs 901\n", "grow");
        assert_eq!(
            branch.details(),
            [
                "  src/a.rs has 901 production lines, over the limit of 300, and 900 at the base. Split it by responsibility. If the project owner approves the rise, add this trailer to a commit of the branch:\n    Rise-Accepted: production_lines src/a.rs\n",
                "",
            ]
        );
    }

    #[test]
    fn a_trailer_in_a_branch_commit_accepts_the_rise() {
        let branch = Branch::forked_with("gate-trailer", "src/a.rs 900\n");
        branch.commit(
            "src/a.rs 901\n",
            "grow\n\nRise-Accepted: production_lines src/a.rs",
        );
        assert_eq!(branch.details(), ["", ""]);
    }

    #[test]
    fn the_working_tree_is_measured_against_the_merge_base_not_the_base_tip() {
        let branch = Branch::forked_with("gate-merge-base", "src/a.rs 900\n");
        branch.advance_base("src/a.rs 950\n");
        branch.commit("src/a.rs 920\n", "grow");
        assert!(branch.details()[0].contains("and 900 at the base"));
    }

    #[test]
    fn a_rise_that_the_base_brought_passes_on_the_merge_commit() {
        let branch = Branch::forked_with("gate-merged-base-rise", "src/a.rs 900\n");
        branch.repository.write("src/b.rs", "");
        branch.repository.commit_all();
        branch.advance_base("src/a.rs 950\n");
        branch.merge_into_base();
        assert_eq!(branch.details_against(Branch::FIRST_PARENT), ["", ""]);
    }

    #[test]
    fn a_rise_that_the_branch_brought_is_refused_on_the_merge_commit() {
        let branch = Branch::forked_with("gate-merged-rise", "src/a.rs 900\n");
        branch.commit("src/a.rs 901\n", "grow");
        branch.merge_into_base();
        assert!(branch.details_against(Branch::FIRST_PARENT)[0].contains("and 900 at the base"));
    }

    #[test]
    fn a_trailer_in_a_branch_commit_accepts_the_rise_on_the_merge_commit() {
        let branch = Branch::forked_with("gate-merged-trailer", "src/a.rs 900\n");
        branch.commit(
            "src/a.rs 901\n",
            "grow\n\nRise-Accepted: production_lines src/a.rs",
        );
        branch.merge_into_base();
        assert_eq!(branch.details_against(Branch::FIRST_PARENT), ["", ""]);
    }

    #[test]
    fn a_fall_and_a_deletion_pass() {
        let branch = Branch::forked_with("gate-fall", "src/a.rs 900\nsrc/b.rs 700\n");
        branch.commit("src/a.rs 899\n", "shrink");
        assert_eq!(branch.details(), ["", ""]);
    }

    #[test]
    fn a_loosened_limit_is_refused() {
        let branch = Branch::forked_with("gate-limit", "");
        branch
            .repository
            .write(CountsFile::LIMITS, "const MAXIMUM_LINES: usize = 301;\n");
        assert!(branch.details()[1].contains("MAXIMUM_LINES is 301, and was 300 at the base"));
    }

    struct MovedCrate {
        repository: TemporaryRepository,
    }

    impl MovedCrate {
        const OLD_FILE: &str = "src/area.rs";
        const NEW_FILE: &str = "src/shapes/area.rs";
        const BASE_ARGUMENTS: usize = 5;
        const BASE_LINES: usize = 400;

        fn with_counts(name: &str, arguments: usize, lines: usize) -> Self {
            let repository = TemporaryRepository::with_package(name);
            repository.write("src/lib.rs", "mod area;\n");
            repository.write(
                Self::OLD_FILE,
                &Self::source(Self::BASE_ARGUMENTS, Self::BASE_LINES),
            );
            repository.commit_all();
            repository.remove(Self::OLD_FILE);
            repository.write("src/lib.rs", "mod shapes;\n");
            repository.write("src/shapes/mod.rs", "mod area;\n");
            repository.write(Self::NEW_FILE, &Self::source(arguments, lines));
            repository.git(&["add", "."]);
            Self { repository }
        }

        fn source(arguments: usize, lines: usize) -> String {
            let parameters = "_: u8, ".repeat(arguments);
            let padding = "\n".repeat(lines - 1);
            format!("struct Area; impl Area {{ fn measure({parameters}) {{}} }}{padding}\n")
        }

        fn refusals(&self, census: &dyn Census) -> String {
            RatchetGateFixture::refusals(self.repository.root(), census)
        }
    }

    #[test]
    fn a_move_at_the_same_count_passes() {
        let moved = MovedCrate::with_counts("gate-move-same", 5, 400);
        assert_eq!(moved.refusals(&DesignRules), "");
        assert_eq!(moved.refusals(&ProductionLineCensus), "");
    }

    #[test]
    fn a_move_at_a_lower_count_over_the_limit_passes() {
        let moved = MovedCrate::with_counts("gate-move-lower", 4, 399);
        assert_eq!(moved.refusals(&DesignRules), "");
        assert_eq!(moved.refusals(&ProductionLineCensus), "");
    }

    #[test]
    fn a_move_at_a_higher_count_is_refused_against_the_count_before_it() {
        let moved = MovedCrate::with_counts("gate-move-higher", 6, 401);
        let design = moved.refusals(&DesignRules);
        assert!(
            design.starts_with("  src/shapes/area.rs::Area::measure has 6 arguments besides self, over the limit of 3, and 5 at the base."),
            "{design}"
        );
        let sizes = moved.refusals(&ProductionLineCensus);
        assert!(
            sizes.starts_with("  src/shapes/area.rs has 401 production lines, over the limit of 300, and 400 at the base."),
            "{sizes}"
        );
    }

    #[test]
    fn head_and_base_pair_by_limit_name_and_a_limit_missing_at_the_base_counts_nothing() {
        let measurement = |name: &'static str, count: usize| Measurement {
            limit: Limit {
                name,
                ..ProductionLineCensus::LIMIT
            },
            counts: Counts::from([("src/a.rs".to_string(), count)]),
        };
        let comparisons = BaseComparison::compare(
            vec![measurement("first", 1), measurement("second", 2)],
            vec![measurement("second", 20)],
        );
        let paired: Vec<(&str, usize, Option<usize>)> = comparisons
            .iter()
            .map(|comparison| {
                (
                    comparison.limit.name,
                    comparison.head["src/a.rs"],
                    comparison.base.get("src/a.rs").copied(),
                )
            })
            .collect();
        assert_eq!(paired, [("first", 1, None), ("second", 2, Some(20))]);
    }
}
