use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::counted_folder::CountedFolder;
use super::program_file::ProgramFile;

pub struct FolderCensus {
    counts: BTreeMap<PathBuf, usize>,
}

impl FolderCensus {
    const TOP_FOLDER: &'static str = ".";
    const FOLDER_SUFFIX: char = '/';

    pub fn of(files: &[&Path]) -> Self {
        let mut counts = BTreeMap::new();
        for file in files {
            *counts.entry(ProgramFile::directory_of(file)).or_default() += 1;
        }
        Self { counts }
    }

    pub fn folders(&self) -> Vec<CountedFolder> {
        self.without_links_to_counted_folders()
            .into_iter()
            .map(|folder| CountedFolder {
                name: Self::name_of(folder),
                modules: self.counts[folder],
            })
            .collect()
    }

    fn without_links_to_counted_folders(&self) -> BTreeSet<&PathBuf> {
        let mut fewest_links_first: Vec<&PathBuf> = self.counts.keys().collect();
        fewest_links_first.sort_by_key(|folder| Self::links_in(folder));
        let mut counted = BTreeSet::new();
        fewest_links_first
            .into_iter()
            .filter(|folder| counted.insert(ProgramFile::canonical(folder)))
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
        format!("{}{}", shown.display(), Self::FOLDER_SUFFIX)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::FolderCensus;
    use crate::cli::temporary_directory::TemporaryDirectory;

    struct CensusFixture;

    impl CensusFixture {
        fn folders(files: &[&Path]) -> Vec<(String, usize)> {
            FolderCensus::of(files)
                .folders()
                .into_iter()
                .map(|folder| (folder.name, folder.modules))
                .collect()
        }
    }

    #[test]
    fn a_folder_counts_the_files_it_directly_holds() {
        let files = ["src/main.knv", "src/lib.knv", "src/cli/run.knv"].map(Path::new);
        assert_eq!(
            CensusFixture::folders(&files),
            [("src/".to_string(), 2), ("src/cli/".to_string(), 1)]
        );
    }

    #[test]
    fn the_folder_of_a_bare_file_is_the_top_folder() {
        assert_eq!(
            CensusFixture::folders(&[Path::new("build.knv")]),
            [("./".to_string(), 1)]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_reached_through_a_link_too_counts_once_at_its_real_path() {
        let directory = TemporaryDirectory::create().expect("a scratch directory is created");
        let real = directory.path().join("real");
        let link = directory.path().join("alias");
        fs::create_dir(&real).expect("the scratch directory is writable");
        std::os::unix::fs::symlink(&real, &link).expect("the scratch directory takes a link");
        assert_eq!(
            CensusFixture::folders(&[&link.join("a.knv"), &real.join("a.knv")]),
            [(format!("{}/", real.display()), 1)]
        );
    }
}
