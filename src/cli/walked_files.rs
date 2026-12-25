use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::counted_folder::CountedFolder;
use super::program_file::ProgramFile;
use crate::source::SourceKind;

pub struct WalkedFiles {
    files: Option<Vec<PathBuf>>,
}

impl Default for WalkedFiles {
    fn default() -> Self {
        Self {
            files: Some(Vec::new()),
        }
    }
}

impl WalkedFiles {
    const TOP_FOLDER: &'static str = ".";

    pub fn add(&mut self, walked: Option<Vec<PathBuf>>) {
        self.files = self
            .files
            .take()
            .zip(walked)
            .map(|(files, walked)| [files, walked].concat());
    }

    pub fn folders(&self) -> Vec<CountedFolder> {
        let mut counts: BTreeMap<PathBuf, usize> = BTreeMap::new();
        for file in self.files.iter().flatten() {
            *counts.entry(ProgramFile::directory_of(file)).or_default() += 1;
        }
        Self::without_links_to_walked_folders(counts.keys())
            .into_iter()
            .map(|folder| CountedFolder {
                name: Self::name_of(folder),
                modules: counts[folder],
            })
            .collect()
    }

    fn without_links_to_walked_folders<'f>(
        folders: impl Iterator<Item = &'f PathBuf>,
    ) -> BTreeSet<&'f PathBuf> {
        let mut fewest_links_first: Vec<&PathBuf> = folders.collect();
        fewest_links_first.sort_by_key(|folder| Self::links_in(folder));
        let mut walked = BTreeSet::new();
        fewest_links_first
            .into_iter()
            .filter(|folder| walked.insert(ProgramFile::canonical(folder)))
            .collect()
    }

    fn links_in(folder: &Path) -> usize {
        folder
            .ancestors()
            .filter(|ancestor| ancestor.is_symlink())
            .count()
    }

    fn name_of(folder: &Path) -> String {
        let shown = if folder.as_os_str().is_empty() {
            Path::new(Self::TOP_FOLDER)
        } else {
            folder
        };
        format!("{}{}", shown.display(), SourceKind::FOLDER_SUFFIX)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::{CountedFolder, WalkedFiles};
    use crate::cli::temporary_directory::TemporaryDirectory;

    struct WalkFixture;

    impl WalkFixture {
        fn folders(files: &[&str]) -> Vec<(String, usize)> {
            let mut walked = WalkedFiles::default();
            walked.add(Some(files.iter().map(PathBuf::from).collect()));
            Self::pairs(walked.folders())
        }

        fn pairs(folders: Vec<CountedFolder>) -> Vec<(String, usize)> {
            folders
                .into_iter()
                .map(|folder| (folder.name, folder.modules))
                .collect()
        }
    }

    #[test]
    fn a_folder_counts_the_files_it_directly_holds() {
        assert_eq!(
            WalkFixture::folders(&["src/main.knv", "src/lib.knv", "src/cli/run.knv"]),
            [("src/".to_string(), 2), ("src/cli/".to_string(), 1)]
        );
    }

    #[test]
    fn the_folder_of_a_bare_file_is_the_top_folder() {
        assert_eq!(
            WalkFixture::folders(&["build.knv"]),
            [("./".to_string(), 1)]
        );
    }

    #[test]
    fn two_walks_count_together() {
        let mut walked = WalkedFiles::default();
        walked.add(Some(vec![PathBuf::from("src/main.knv")]));
        walked.add(Some(vec![PathBuf::from("tests/main.knv")]));
        assert_eq!(
            WalkFixture::pairs(walked.folders()),
            [("src/".to_string(), 1), ("tests/".to_string(), 1)]
        );
    }

    #[test]
    fn a_failed_walk_leaves_no_folder() {
        let mut walked = WalkedFiles::default();
        walked.add(Some(vec![PathBuf::from("src/main.knv")]));
        walked.add(None);
        walked.add(Some(vec![PathBuf::from("tests/main.knv")]));
        assert_eq!(walked.folders(), []);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_walked_through_a_link_too_counts_once_at_its_real_path() {
        let directory = TemporaryDirectory::create().expect("a scratch directory is created");
        let real = directory.path().join("real");
        let link = directory.path().join("alias");
        fs::create_dir(&real).expect("the scratch directory is writable");
        std::os::unix::fs::symlink(&real, &link).expect("the scratch directory takes a link");
        let mut walked = WalkedFiles::default();
        walked.add(Some(vec![link.join("a.knv"), real.join("a.knv")]));
        assert_eq!(
            WalkFixture::pairs(walked.folders()),
            [(format!("{}/", real.display()), 1)]
        );
    }
}
