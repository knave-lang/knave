use std::fs;
use std::path::Path;

use crate::checks::Check;
use crate::failure::TaskFailure;
use crate::fork_point::ForkPoint;
use crate::git::Git;
use crate::limit_approvals::LimitApprovals;
use crate::limit_constants::LimitConstants;
use crate::loosened_limit::LoosenedLimit;
use crate::renames::Renames;

pub struct LimitGuard {
    file: &'static str,
    compared: usize,
    refused: Vec<LoosenedLimit>,
}

impl LimitGuard {
    pub fn compare(
        root: &Path,
        fork_point: &ForkPoint,
        file: &'static str,
    ) -> Result<Self, TaskFailure> {
        let git = Git::new(root);
        let approvals = LimitApprovals::since(&git, fork_point.as_str())?;
        let head = Self::head_limits(root, file)?;
        let (compared, mut refused) = match Self::base_limits(&git, fork_point, file)? {
            Some(base) => (base.count(), base.loosened_in(&head)),
            None => (0, vec![LoosenedLimit::without_base_file(file)]),
        };
        refused.retain(|limit| !limit.is_accepted_by(&approvals));
        Ok(Self {
            file,
            compared,
            refused,
        })
    }

    fn head_limits(root: &Path, file: &str) -> Result<LimitConstants, TaskFailure> {
        let path = root.join(file);
        let text =
            fs::read_to_string(&path).map_err(|error| TaskFailure::unreadable(&path, error))?;
        LimitConstants::parse(file, &text)
    }

    fn base_limits(
        git: &Git,
        fork_point: &ForkPoint,
        file: &str,
    ) -> Result<Option<LimitConstants>, TaskFailure> {
        let renames = Renames::since(git, fork_point.as_str())?;
        let base_file = renames.base_path(file);
        git.file_at(fork_point.as_str(), base_file)?
            .map(|text| LimitConstants::parse(base_file, &text))
            .transpose()
    }
}

impl Check for LimitGuard {
    fn passes(&self) -> bool {
        self.refused.is_empty()
    }

    fn summary(&self) -> String {
        format!(
            "{} limits of {} compared with the base: {} of them loosened without a `{}:` trailer",
            self.compared,
            self.file,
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
    use crate::design::DesignRules;
    use crate::fork_point::ForkPoint;
    use crate::gate::QualityGate;
    use crate::git::Git;
    use crate::production_lines::ProductionLineCensus;
    use crate::temporary_repository::TemporaryRepository;
    use crate::workspace::WorkspaceFixture;

    struct LimitBranch {
        repository: TemporaryRepository,
    }

    impl LimitBranch {
        const BASE: &str = "base";
        const FILE: &str = "xtask/src/limits.rs";
        const BASE_LIMITS: &str =
            "const MAXIMUM_CRAP: f64 = 8.0;\nconst MINIMUM_COVERAGE: f64 = 99.0;\n";
        const LOOSENED_LIMITS: &str =
            "const MAXIMUM_CRAP: f64 = 9.0;\nconst MINIMUM_COVERAGE: f64 = 98.0;\n";

        fn forked(name: &str) -> Self {
            Self::forked_with_file(name, Self::FILE)
        }

        fn forked_with_file(name: &str, file: &str) -> Self {
            let repository = TemporaryRepository::initialized(name);
            repository.write(file, Self::BASE_LIMITS);
            repository.commit_all();
            repository.git(&["branch", Self::BASE]);
            Self { repository }
        }

        fn commit(&self, limits: &str, message: &str) {
            self.repository.write(Self::FILE, limits);
            self.repository.commit_all_with_message(message);
        }

        fn guard(&self) -> LimitGuard {
            let root = self.repository.root();
            let fork_point = ForkPoint::resolve(&Git::new(root), Self::BASE)
                .expect("the branch forks from the base");
            LimitGuard::compare(root, &fork_point, Self::FILE).expect("the limits compare")
        }
    }

    #[test]
    fn each_loosened_limit_is_refused_by_name() {
        let branch = LimitBranch::forked("limits-loosened");
        branch.commit(LimitBranch::LOOSENED_LIMITS, "loosen");
        let guard = branch.guard();
        assert!(!guard.passes());
        assert_eq!(
            guard.summary(),
            "2 limits of xtask/src/limits.rs compared with the base: 2 of them loosened without a `Limit-Raised:` trailer"
        );
        let details = guard.details();
        assert!(details.contains("  MAXIMUM_CRAP is 9, and was 8 at the base."));
        assert!(details.contains("    Limit-Raised: MAXIMUM_CRAP\n"));
        assert!(details.contains("  MINIMUM_COVERAGE is 98, and was 99 at the base."));
        assert!(details.contains("    Limit-Raised: MINIMUM_COVERAGE\n"));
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
    fn limits_are_compared_through_a_rename_of_their_file() {
        let old_file = "xtask/src/thresholds.rs";
        let branch = LimitBranch::forked_with_file("limits-renamed", old_file);
        branch.repository.git(&["mv", old_file, LimitBranch::FILE]);
        branch.commit(
            &LimitBranch::BASE_LIMITS.replace("8.0", "9.0"),
            "move and loosen",
        );
        let details = branch.guard().details();
        assert!(details.contains("MAXIMUM_CRAP is 9"), "{details}");
    }

    #[test]
    fn limits_extracted_into_a_file_that_the_base_lacks_are_refused() {
        let branch = LimitBranch::forked_with_file("limits-extracted", "xtask/src/design.rs");
        branch.commit(LimitBranch::LOOSENED_LIMITS, "extract and loosen");
        let details = branch.guard().details();
        assert!(
            details
                .starts_with("  xtask/src/limits.rs holds limits but does not exist at the base"),
            "{details}"
        );
        assert!(
            details.ends_with("    Limit-Raised: xtask/src/limits.rs\n"),
            "{details}"
        );
    }

    #[test]
    fn a_trailer_that_names_a_new_limits_file_accepts_it() {
        let branch =
            LimitBranch::forked_with_file("limits-extracted-accepted", "xtask/src/design.rs");
        branch.commit(
            LimitBranch::BASE_LIMITS,
            "extract\n\nLimit-Raised: xtask/src/limits.rs",
        );
        assert!(branch.guard().passes());
    }

    #[test]
    fn every_limit_of_this_repository_is_compared() {
        let root = WorkspaceFixture::repository_root();
        let head = ForkPoint::resolve(&Git::new(root), "HEAD").expect("HEAD resolves");
        let compared = [
            DesignRules::FILE,
            QualityGate::FILE,
            ProductionLineCensus::FILE,
        ]
        .map(|file| {
            LimitGuard::compare(root, &head, file)
                .expect("the limits compare")
                .compared
        });
        assert_eq!(compared, [9, 2, 1]);
    }
}
