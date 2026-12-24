use std::path::Path;

use crate::checks::Check;
use crate::failure::TaskFailure;
use crate::fork_point::ForkPoint;
use crate::git::Git;
use crate::limit_approvals::LimitApprovals;
use crate::limit_constants::LimitConstants;
use crate::loosened_limit::LoosenedLimit;
use crate::ratchet::Unit;
use crate::revision_tree::RevisionTree;

pub struct LimitGuard {
    compared: usize,
    refused: Vec<LoosenedLimit>,
}

impl LimitGuard {
    const UNIT: Unit = Unit::new("limit", "limits");

    pub fn since(root: &Path, fork_point: &ForkPoint) -> Result<Self, TaskFailure> {
        let base = RevisionTree::extract(root, fork_point.as_str())?;
        let approvals = LimitApprovals::since(&Git::new(root), fork_point.as_str())?;
        Self::compare(root, &base, &approvals)
    }

    pub fn compare(
        root: &Path,
        base: &RevisionTree,
        approvals: &LimitApprovals,
    ) -> Result<Self, TaskFailure> {
        let head = LimitConstants::read(root)?;
        let base = LimitConstants::read(base.root())?;
        let mut refused = base.loosened_in(&head);
        refused.retain(|limit| !limit.is_accepted_by(approvals));
        Ok(Self {
            compared: base.count(),
            refused,
        })
    }
}

impl Check for LimitGuard {
    fn passes(&self) -> bool {
        self.refused.is_empty()
    }

    fn summary(&self) -> String {
        format!(
            "{} of {}/ compared with the base: {} of them loosened without a `{}:` trailer",
            Self::UNIT.count(self.compared),
            LimitConstants::DIRECTORY,
            self.refused.len(),
            LimitApprovals::TRAILER
        )
    }

    fn details(&self) -> String {
        self.refused
            .iter()
            .map(|limit| format!("  {}\n", limit.refusal()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::LimitGuard;
    use crate::checks::Check;
    use crate::fork_point::ForkPoint;
    use crate::git::Git;
    use crate::temporary_repository::TemporaryRepository;

    struct LimitBranch {
        repository: TemporaryRepository,
    }

    impl LimitBranch {
        const BASE: &str = "base";
        const FILE: &str = "xtask/src/limits.rs";
        const OTHER_FILE: &str = "xtask/src/census.rs";
        const NEW_FILE: &str = "xtask/src/design/thresholds.rs";
        const BASE_LIMITS: &str =
            "const MAXIMUM_CRAP: f64 = 8.0;\nconst MINIMUM_COVERAGE: f64 = 99.0;\n";
        const LOOSENED_LIMITS: &str =
            "const MAXIMUM_CRAP: f64 = 9.0;\nconst MINIMUM_COVERAGE: f64 = 98.0;\n";

        fn forked(name: &str) -> Self {
            Self::forked_with_limits(name, Self::BASE_LIMITS)
        }

        fn forked_with_limits(name: &str, limits: &str) -> Self {
            let repository = TemporaryRepository::initialized(name);
            repository.write(Self::FILE, limits);
            repository.write(Self::OTHER_FILE, "struct Census;\n");
            repository.commit_all();
            repository.git(&["branch", Self::BASE]);
            Self { repository }
        }

        fn commit(&self, limits: &str, message: &str) {
            self.repository.write(Self::FILE, limits);
            self.repository.commit_all_with_message(message);
        }

        fn commit_moved_to(&self, file: &str, limits: &str) {
            self.repository.write(file, limits);
            self.commit("struct Limits;\n", "move the limits");
        }

        fn guard(&self) -> LimitGuard {
            let root = self.repository.root();
            let fork_point = ForkPoint::resolve(&Git::new(root), Self::BASE)
                .expect("the branch forks from the base");
            LimitGuard::since(root, &fork_point).expect("the limits compare")
        }

        fn assert_both_limits_are_refused(&self) {
            let details = self.guard().details();
            for refusal in [
                "  MAXIMUM_CRAP is 9, and was 8 at the base.",
                "    Limit-Raised: MAXIMUM_CRAP\n",
                "  MINIMUM_COVERAGE is 98, and was 99 at the base.",
                "    Limit-Raised: MINIMUM_COVERAGE\n",
            ] {
                assert!(details.contains(refusal), "no `{refusal}` in {details}");
            }
        }
    }

    #[test]
    fn each_loosened_limit_is_refused_by_name() {
        let branch = LimitBranch::forked("limits-loosened");
        branch.commit(LimitBranch::LOOSENED_LIMITS, "loosen");
        assert!(!branch.guard().passes());
        branch.assert_both_limits_are_refused();
    }

    #[test]
    fn the_summary_counts_the_compared_and_the_refused_limits() {
        let branch = LimitBranch::forked("limits-summary");
        branch.commit(LimitBranch::LOOSENED_LIMITS, "loosen");
        assert_eq!(
            branch.guard().summary(),
            "2 limits of xtask/src/ compared with the base: 2 of them loosened without a `Limit-Raised:` trailer"
        );
    }

    #[test]
    fn the_summary_names_a_single_limit_in_the_singular() {
        let branch =
            LimitBranch::forked_with_limits("limits-singular", "const MAXIMUM_CRAP: f64 = 8.0;\n");
        assert!(
            branch
                .guard()
                .summary()
                .starts_with("1 limit of xtask/src/ compared")
        );
    }

    #[test]
    fn a_trailer_accepts_only_the_limit_it_names() {
        let branch = LimitBranch::forked("limits-one-trailer");
        branch.commit(
            LimitBranch::LOOSENED_LIMITS,
            "loosen\n\nLimit-Raised: MAXIMUM_CRAP",
        );
        let details = branch.guard().details();
        assert!(!details.contains("MAXIMUM_CRAP"), "{details}");
        assert!(details.contains("MINIMUM_COVERAGE"), "{details}");
    }

    #[test]
    fn a_trailer_for_each_loosened_limit_passes() {
        let branch = LimitBranch::forked("limits-trailers");
        branch.commit(
            LimitBranch::LOOSENED_LIMITS,
            "loosen\n\nLimit-Raised: MAXIMUM_CRAP\nLimit-Raised: MINIMUM_COVERAGE",
        );
        assert!(branch.guard().passes());
    }

    #[test]
    fn a_tightened_limit_needs_no_trailer() {
        let branch = LimitBranch::forked("limits-tightened");
        branch.commit(
            "const MAXIMUM_CRAP: f64 = 7.0;\nconst MINIMUM_COVERAGE: f64 = 99.5;\n",
            "tighten",
        );
        assert!(branch.guard().passes());
    }

    #[test]
    fn limits_loosened_in_a_move_to_a_file_that_the_base_holds_are_refused() {
        let branch = LimitBranch::forked("limits-moved-to-existing");
        branch.commit_moved_to(LimitBranch::OTHER_FILE, LimitBranch::LOOSENED_LIMITS);
        branch.assert_both_limits_are_refused();
    }

    #[test]
    fn limits_loosened_in_a_move_to_a_new_file_are_refused() {
        let branch = LimitBranch::forked("limits-moved-to-new");
        branch.commit_moved_to(LimitBranch::NEW_FILE, LimitBranch::LOOSENED_LIMITS);
        branch.assert_both_limits_are_refused();
    }

    #[test]
    fn a_move_of_unchanged_limits_needs_no_trailer() {
        for (name, file) in [
            ("limits-kept-existing", LimitBranch::OTHER_FILE),
            ("limits-kept-new", LimitBranch::NEW_FILE),
        ] {
            let branch = LimitBranch::forked(name);
            branch.commit_moved_to(file, LimitBranch::BASE_LIMITS);
            assert!(branch.guard().passes(), "{file}");
        }
    }

    #[test]
    fn a_copy_of_a_limit_in_another_file_is_refused() {
        let branch = LimitBranch::forked("limits-copied");
        branch
            .repository
            .write(LimitBranch::OTHER_FILE, "const MAXIMUM_CRAP: f64 = 9.0;\n");
        let details = branch.guard().details();
        assert!(
            details.starts_with("  MAXIMUM_CRAP is defined 2 times"),
            "{details}"
        );
    }
}
