use std::path::{Component, Path, PathBuf};

use crate::language::Language;

pub struct BuildDirectory {
    working_directory: PathBuf,
}

impl BuildDirectory {
    pub const PARENT: &str = "target";
    const OUTSIDE_SUFFIX: &str = "-outside";

    pub fn new(working_directory: PathBuf) -> Self {
        Self { working_directory }
    }

    pub fn root() -> PathBuf {
        Path::new(Self::PARENT).join(Language::NAME)
    }

    fn outside_root() -> PathBuf {
        Path::new(Self::PARENT).join(format!("{}{}", Language::NAME, Self::OUTSIDE_SUFFIX))
    }

    pub fn for_entry(&self, entry: &Path) -> PathBuf {
        match entry.strip_prefix(&self.working_directory) {
            Ok(relative) => Self::root().join(relative),
            Err(_) => Self::outside_root().join(Self::without_root(entry)),
        }
    }

    fn without_root(entry: &Path) -> PathBuf {
        entry
            .components()
            .filter(|component| matches!(component, Component::Normal(_)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::BuildDirectory;
    use crate::language::Language;

    struct BuildDirectoryFixture {
        directory: BuildDirectory,
    }

    impl BuildDirectoryFixture {
        const WORKING_DIRECTORY: &str = "/work";

        fn new() -> Self {
            Self {
                directory: BuildDirectory::new(Self::WORKING_DIRECTORY.into()),
            }
        }

        fn for_entry(&self, entry: &str) -> PathBuf {
            self.directory.for_entry(Path::new(entry))
        }
    }

    #[test]
    fn roots_builds_in_a_language_directory_under_the_build_parent() {
        assert_eq!(
            BuildDirectory::root(),
            Path::new(BuildDirectory::PARENT).join(Language::NAME)
        );
    }

    #[test]
    fn mirrors_an_entry_file_under_the_root() {
        assert_eq!(
            BuildDirectoryFixture::new().for_entry("/work/shapes/geometry.knv"),
            BuildDirectory::root().join("shapes").join("geometry.knv")
        );
    }

    #[test]
    fn keeps_an_entry_apart_from_a_directory_of_its_stem() {
        let fixture = BuildDirectoryFixture::new();
        let entry = fixture.for_entry("/work/x/program.knv");
        let nested = fixture.for_entry("/work/x/program/program.knv");
        assert!(!nested.starts_with(&entry) && !entry.starts_with(&nested));
    }

    #[test]
    fn keeps_an_entry_outside_the_working_directory_apart_from_an_outside_subtree() {
        let fixture = BuildDirectoryFixture::new();
        let outside = fixture.for_entry("/shared/program.knv");
        let subtree = fixture.for_entry("/work/outside/shared/program.knv");
        assert_ne!(outside, subtree);
        assert_eq!(
            outside,
            BuildDirectory::outside_root()
                .join("shared")
                .join("program.knv")
        );
    }
}
