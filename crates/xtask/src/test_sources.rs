use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::failure::TaskFailure;
use crate::functions::SourceTree;
use crate::source_file::SourceFile;
use crate::workspace::CargoWorkspace;

pub struct TestSources {
    root: PathBuf,
}

impl TestSources {
    const FIXTURES: &str = "fixtures";

    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    pub fn files(&self) -> Result<Vec<SourceFile>, TaskFailure> {
        let directories = self.directories()?;
        let fixtures = directories
            .iter()
            .map(|directory| directory.join(Self::FIXTURES))
            .collect();
        SourceTree::new(&self.root, directories)
            .without(fixtures)
            .files()
    }

    fn directories(&self) -> Result<BTreeSet<PathBuf>, TaskFailure> {
        let mut directories = CargoWorkspace::read(&self.root)?
            .directories_with_tooling()
            .tests;
        directories.retain(|directory| directory.is_dir());
        Ok(directories)
    }
}

#[cfg(test)]
mod tests {
    use super::TestSources;
    use crate::temporary_repository::TemporaryRepository;

    struct TestedPackage;

    impl TestedPackage {
        fn test_files(name: &str, files: &[&str]) -> Vec<String> {
            let repository = TemporaryRepository::with_package(name);
            for file in files {
                repository.write(file, "fn helper() {}\n");
            }
            TestSources::new(repository.root())
                .files()
                .expect("the package reads")
                .iter()
                .map(|file| file.relative().to_string())
                .collect()
        }
    }

    #[test]
    fn files_cover_the_tests_directory_at_every_depth_but_no_fixture() {
        assert_eq!(
            TestedPackage::test_files(
                "test-sources",
                &[
                    "tests/area.rs",
                    "tests/cli/main.rs",
                    "tests/fixtures/shapes/src/lib.rs",
                ]
            ),
            ["tests/area.rs", "tests/cli/main.rs"]
        );
    }

    #[test]
    fn a_package_without_a_tests_directory_has_no_test_file() {
        assert!(TestedPackage::test_files("test-sources-none", &[]).is_empty());
    }
}
