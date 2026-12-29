use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::failure::TaskFailure;

pub struct Directory<'a> {
    source: &'a Path,
}

impl<'a> Directory<'a> {
    pub fn new(source: &'a Path) -> Self {
        Self { source }
    }

    pub fn copy_to(&self, target: &Path) -> Result<(), TaskFailure> {
        self.copy_entries(target).map_err(|error| {
            TaskFailure::new(format!(
                "cannot copy `{}` to `{}`: {error}",
                self.source.display(),
                target.display()
            ))
        })
    }

    pub fn bytes(&self) -> Result<u64, TaskFailure> {
        self.entry_bytes()
            .map_err(|error| TaskFailure::unreadable(self.source, error))
    }

    fn copy_entries(&self, target: &Path) -> io::Result<()> {
        fs::create_dir_all(target)?;
        self.entries()?.into_iter().try_for_each(|entry| {
            let copied = target.join(entry.file_name().unwrap_or_default());
            match entry.is_dir() {
                true => Directory::new(&entry).copy_entries(&copied),
                false => fs::copy(&entry, copied).map(drop),
            }
        })
    }

    fn entry_bytes(&self) -> io::Result<u64> {
        self.entries()?
            .iter()
            .map(|entry| match entry.is_dir() {
                true => Directory::new(entry).entry_bytes(),
                false => Ok(fs::symlink_metadata(entry)?.len()),
            })
            .sum()
    }

    fn entries(&self) -> io::Result<Vec<PathBuf>> {
        fs::read_dir(self.source)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temporary_repository::TemporaryRepository;

    #[test]
    fn copies_every_file_below_it_and_counts_their_bytes() {
        let files = TemporaryRepository::outside_git("footprint-directory");
        files.write("source/project.knv", "12345");
        files.write("source/src/main.knv", "123");
        let copied = files.root().join("worktree");
        Directory::new(&files.root().join("source"))
            .copy_to(&copied)
            .unwrap();
        assert_eq!(
            fs::read_to_string(copied.join("src/main.knv")).unwrap(),
            "123"
        );
        assert_eq!(Directory::new(&copied).bytes().unwrap(), 8);
    }

    #[test]
    fn a_missing_directory_fails_by_name() {
        let missing = Directory::new(Path::new("no/such/sources"));
        let copy_failure = missing.copy_to(&std::env::temp_dir()).unwrap_err();
        let read_failure = missing.bytes().unwrap_err();
        for failure in [copy_failure, read_failure] {
            assert!(failure.to_string().contains("no/such/sources"), "{failure}");
        }
    }
}
