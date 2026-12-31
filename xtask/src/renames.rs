mod folder_moves;

use std::collections::BTreeMap;

use folder_moves::FolderMoves;

use crate::failure::TaskFailure;
use crate::git::Git;
use crate::ratchet::Counts;

pub struct Renames {
    new_paths: BTreeMap<String, String>,
    folder_moves: FolderMoves,
}

impl Renames {
    const FIELD_SEPARATOR: char = '\0';
    const SUBJECT_SEPARATOR: &str = "::";

    pub fn since(git: &Git, base: &str) -> Result<Self, TaskFailure> {
        let output = git.succeed(&[
            "diff",
            "--find-renames",
            "--diff-filter=R",
            "--name-status",
            "-z",
            base,
        ])?;
        Ok(Self::parse(&String::from_utf8_lossy(&output)))
    }

    fn parse(name_status: &str) -> Self {
        let mut fields = name_status.split_terminator(Self::FIELD_SEPARATOR);
        let mut new_paths = BTreeMap::new();
        while let (Some(_similarity), Some(old), Some(new)) =
            (fields.next(), fields.next(), fields.next())
        {
            new_paths.insert(old.to_string(), new.to_string());
        }
        Self {
            folder_moves: FolderMoves::of_renamed_files(&new_paths),
            new_paths,
        }
    }

    pub fn carry(&self, base: &Counts, head: &Counts) -> Counts {
        let mut carried = Counts::new();
        for (subject, &count) in base {
            let current = self
                .subject_in_renamed_file(subject)
                .or_else(|| self.moved_folder(subject, base, head))
                .unwrap_or_else(|| subject.clone());
            let largest = carried.entry(current).or_default();
            *largest = count.max(*largest);
        }
        carried
    }

    fn subject_in_renamed_file(&self, subject: &str) -> Option<String> {
        let file = subject
            .split_once(Self::SUBJECT_SEPARATOR)
            .map_or(subject, |(file, _)| file);
        let new = self.new_paths.get(file)?;
        Some(format!("{new}{}", &subject[file.len()..]))
    }

    fn moved_folder(&self, folder: &str, base: &Counts, head: &Counts) -> Option<String> {
        let destination = self.folder_moves.sole_destination(folder)?;
        let is_vacated = !head.contains_key(folder);
        let is_destination_new = !base.contains_key(destination);
        (is_vacated && is_destination_new).then(|| destination.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::Renames;
    use crate::git::Git;
    use crate::ratchet::Counts;
    use crate::temporary_repository::TemporaryRepository;

    struct MovedFile;

    impl MovedFile {
        fn renames(name: &str) -> Renames {
            let repository = TemporaryRepository::initialized(name);
            repository.write("src/shape area.rs", "fn area() {}\n");
            repository.write("src/kept.rs", "fn kept() {}\n");
            repository.commit_all();
            repository.git(&["mv", "src/shape area.rs", "src/area.rs"]);
            Renames::since(&Git::new(repository.root()), "HEAD").expect("the diff reads")
        }

        fn counts(subjects: [&str; 3]) -> Counts {
            subjects
                .into_iter()
                .zip(1..)
                .map(|(subject, count)| (subject.to_string(), count))
                .collect()
        }
    }

    #[test]
    fn a_count_follows_its_file_and_each_subject_within_it() {
        let base = MovedFile::counts([
            "src/shape area.rs",
            "src/shape area.rs::Shape::area",
            "src/kept.rs::Kept",
        ]);
        let carried = MovedFile::counts([
            "src/area.rs",
            "src/area.rs::Shape::area",
            "src/kept.rs::Kept",
        ]);
        let renames = MovedFile::renames("renames-carry");
        assert_eq!(renames.carry(&base, &carried), carried);
    }
}
