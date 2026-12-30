use std::path::Path;

use crate::changed_lines::ChangedLines;
use crate::complexity_limit::ComplexityLimit;
use crate::failure::TaskFailure;
use crate::functions::{SourceFunction, SourceTree};
use crate::gate::QualityGate;
use crate::workspace::CargoWorkspace;

pub struct ChangedFunctions {
    functions: Vec<SourceFunction>,
}

impl ChangedFunctions {
    pub fn find(root: &Path, changed: &ChangedLines) -> Result<Self, TaskFailure> {
        let directories = CargoWorkspace::read(root)?.source_directories();
        let functions = SourceTree::new(root, directories)
            .functions()?
            .into_iter()
            .filter(|function| changed.touches(&function.file, function.lines))
            .collect();
        Ok(Self { functions })
    }

    pub fn complexity_limit(self) -> ComplexityLimit {
        ComplexityLimit::new(QualityGate::MAXIMUM_CRAP, self.functions)
    }
}

#[cfg(test)]
mod tests {
    use super::ChangedFunctions;
    use crate::changed_lines::ChangedLines;
    use crate::checks::Check;
    use crate::fork_point::ForkPoint;
    use crate::gate::QualityGate;
    use crate::git::Git;
    use crate::temporary_repository::TemporaryRepository;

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
