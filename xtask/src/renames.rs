use std::collections::BTreeMap;

use crate::failure::TaskFailure;
use crate::git::Git;
use crate::ratchet::Counts;

pub struct Renames {
    new_paths: BTreeMap<String, String>,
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
        Self { new_paths }
    }

    pub fn carry(&self, base: Counts) -> Counts {
        base.into_iter()
            .map(|(subject, count)| (self.current_subject(subject), count))
            .collect()
    }

    pub fn base_path<'a>(&'a self, path: &'a str) -> &'a str {
        self.new_paths
            .iter()
            .find(|(_, new)| *new == path)
            .map_or(path, |(old, _)| old)
    }

    fn current_subject(&self, subject: String) -> String {
        let file = subject
            .split_once(Self::SUBJECT_SEPARATOR)
            .map_or(subject.as_str(), |(file, _)| file);
        match self.new_paths.get(file) {
            Some(new) => format!("{new}{}", &subject[file.len()..]),
            None => subject,
        }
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
        assert_eq!(MovedFile::renames("renames-carry").carry(base), carried);
    }

    #[test]
    fn a_path_knows_its_path_at_the_base() {
        let renames = MovedFile::renames("renames-base-path");
        assert_eq!(renames.base_path("src/area.rs"), "src/shape area.rs");
        assert_eq!(renames.base_path("src/kept.rs"), "src/kept.rs");
    }
}
