use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::design::folder_files::FolderFiles;
use crate::source_file::SourceFile;

pub struct FolderMoves {
    destinations: BTreeMap<String, BTreeSet<String>>,
}

impl FolderMoves {
    pub fn of_renamed_files(new_paths: &BTreeMap<String, String>) -> Self {
        let mut destinations: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (old, new) in new_paths {
            if SourceFile::is_rust(Path::new(old)) {
                destinations
                    .entry(FolderFiles::folder_of(old))
                    .or_default()
                    .insert(FolderFiles::folder_of(new));
            }
        }
        Self { destinations }
    }

    pub fn sole_destination(&self, folder: &str) -> Option<&str> {
        let destinations = self.destinations.get(folder)?;
        let first = destinations.first()?;
        (destinations.len() == 1).then_some(first)
    }
}
