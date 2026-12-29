use std::path::Path;

use crate::failure::TaskFailure;
use crate::git::Git;
use crate::ratchet::Counts;
use crate::source_file::SourceFile;

pub struct FolderFiles;

impl FolderFiles {
    const ROOT_FOLDER: &str = ".";

    pub fn count(root: &Path) -> Result<Counts, TaskFailure> {
        let mut counts = Counts::new();
        for file in Git::new(root).files_not_ignored()? {
            if Self::is_rust(&file) {
                *counts.entry(Self::folder_of(&file)).or_default() += 1;
            }
        }
        Ok(counts)
    }

    fn is_rust(file: &str) -> bool {
        Path::new(file)
            .extension()
            .is_some_and(|extension| extension == SourceFile::EXTENSION)
    }

    fn folder_of(file: &str) -> String {
        file.rsplit_once('/')
            .map_or(Self::ROOT_FOLDER, |(folder, _)| folder)
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::FolderFiles;
    use crate::ratchet::Counts;
    use crate::temporary_repository::TemporaryRepository;
    use crate::workspace::WorkspaceFixture;

    struct Folders;

    impl Folders {
        fn counted(name: &str, files: &[&str]) -> Counts {
            let repository = TemporaryRepository::initialized(name);
            for file in files {
                repository.write(file, "");
            }
            FolderFiles::count(repository.root()).expect("the repository lists its files")
        }
    }

    #[test]
    fn only_the_rust_files_directly_in_a_folder_count() {
        let counts = Folders::counted(
            "folders-direct",
            &[
                "src/a.rs",
                "src/b.rs",
                "src/notes.md",
                "src/rs",
                "src/first/c.rs",
                "src/second/deep/d.rs",
            ],
        );
        let expected = [("src", 2), ("src/first", 1), ("src/second/deep", 1)];
        assert_eq!(
            counts,
            expected
                .map(|(folder, count)| (folder.to_string(), count))
                .into()
        );
    }

    #[test]
    fn a_file_at_the_root_counts_for_the_root_folder() {
        let counts = Folders::counted("folders-root", &["build.rs"]);
        assert_eq!(counts, Counts::from([(".".to_string(), 1)]));
    }

    #[test]
    fn every_folder_with_rust_files_in_the_repository_is_counted() {
        let counts = FolderFiles::count(WorkspaceFixture::repository_root())
            .expect("the repository lists its files");
        for folder in [
            ".",
            "src",
            "expand/src",
            "semantics/src/types",
            "xtask/src",
            "xtask/agree/src",
            "tests",
            "tests/support",
            "prelude/runtime",
        ] {
            assert!(counts.contains_key(folder), "`{folder}` is not counted");
        }
    }
}
