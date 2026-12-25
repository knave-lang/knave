use std::fs;
use std::path::{Path, PathBuf};

use crate::census::Census;
use crate::failure::TaskFailure;
use crate::ratchet::{Counts, Limit, Measurement, Unit};
use crate::rules_file::RulesFile;

pub struct LanguageRulesCensus;

impl LanguageRulesCensus {
    const INDEX: &str = "docs/language.md";
    const FOLDER: &str = "docs/language";
    const EXTENSION: &str = "md";

    const MAXIMUM_LANGUAGE_FILE_WORDS: usize = 3500;
    const MAXIMUM_LANGUAGE_INDEX_WORDS: usize = 1000;
    const MAXIMUM_LANGUAGE_LINE_CHARACTERS: usize = 400;

    const FILE_WORDS: Limit = Limit {
        name: "language_file_words",
        maximum: Self::MAXIMUM_LANGUAGE_FILE_WORDS,
        subjects: "files of docs/language/",
        unit: Unit::new("word", "words"),
        advice: "Move one topic to a new file with its own row in docs/language.md.",
    };
    const INDEX_WORDS: Limit = Limit {
        name: "language_index_words",
        maximum: Self::MAXIMUM_LANGUAGE_INDEX_WORDS,
        subjects: "index of docs/language/",
        unit: Unit::new("word", "words"),
        advice: "Shorten its rows.",
    };
    const LINE_CHARACTERS: Limit = Limit {
        name: "language_line_characters",
        maximum: Self::MAXIMUM_LANGUAGE_LINE_CHARACTERS,
        subjects: "files of language rules",
        unit: Unit::new(
            "character in its longest line outside code",
            "characters in its longest line outside code",
        ),
        advice: "Write one sentence per paragraph, or turn the line into a list. `grep -nE '.{401}' <file>` finds the line.",
    };

    fn index(root: &Path) -> Result<Vec<RulesFile>, TaskFailure> {
        if root.join(Self::INDEX).is_file() {
            Ok(vec![Self::read(root, Self::INDEX.to_string())?])
        } else {
            Ok(Vec::new())
        }
    }

    fn files(root: &Path) -> Result<Vec<RulesFile>, TaskFailure> {
        let folder = root.join(Self::FOLDER);
        if !folder.is_dir() {
            return Ok(Vec::new());
        }
        Self::markdown_names(&folder)?
            .into_iter()
            .map(|name| Self::read(root, format!("{}/{name}", Self::FOLDER)))
            .collect()
    }

    fn read(root: &Path, relative: String) -> Result<RulesFile, TaskFailure> {
        let path = root.join(&relative);
        let text =
            fs::read_to_string(&path).map_err(|error| TaskFailure::unreadable(&path, error))?;
        Ok(RulesFile::new(relative, text))
    }

    fn markdown_names(folder: &Path) -> Result<Vec<String>, TaskFailure> {
        let entries =
            fs::read_dir(folder).map_err(|error| TaskFailure::unreadable(folder, error))?;
        let paths: Vec<PathBuf> = entries
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<_, _>>()
            .map_err(|error| TaskFailure::unreadable(folder, error))?;
        Ok(paths
            .iter()
            .filter(|path| path.extension().is_some_and(|it| it == Self::EXTENSION))
            .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .collect())
    }

    fn word_counts(files: &[RulesFile]) -> Counts {
        Self::counts(files.iter(), RulesFile::word_count)
    }

    fn counts<'f>(
        files: impl Iterator<Item = &'f RulesFile>,
        measure: fn(&RulesFile) -> usize,
    ) -> Counts {
        files
            .map(|file| (file.relative().to_string(), measure(file)))
            .collect()
    }
}

impl Census for LanguageRulesCensus {
    fn measure(&self, root: &Path) -> Result<Vec<Measurement>, TaskFailure> {
        let index = Self::index(root)?;
        let files = Self::files(root)?;
        let every_file = index.iter().chain(&files);
        Ok(vec![
            Measurement {
                limit: Self::FILE_WORDS,
                counts: Self::word_counts(&files),
            },
            Measurement {
                limit: Self::INDEX_WORDS,
                counts: Self::word_counts(&index),
            },
            Measurement {
                limit: Self::LINE_CHARACTERS,
                counts: Self::counts(every_file, RulesFile::longest_line_length),
            },
        ])
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::LanguageRulesCensus;
    use crate::census::Census;
    use crate::fork_point::ForkPoint;
    use crate::git::Git;
    use crate::ratchet_gate::RatchetGate;
    use crate::temporary_repository::TemporaryRepository;
    use crate::workspace::WorkspaceFixture;

    struct RulesRepository {
        repository: TemporaryRepository,
    }

    impl RulesRepository {
        const FILE: &str = "docs/language/loans.md";

        fn forked_without_rules(name: &str) -> Self {
            let repository = TemporaryRepository::with_package(name);
            repository.commit_all();
            Self { repository }
        }

        fn refusals_of(name: &str, file: &str, text: &str) -> String {
            let rules = Self::forked_without_rules(name);
            rules.repository.write(file, text);
            rules.refusals()
        }

        fn refusals(&self) -> String {
            Self::refusals_in(self.repository.root())
        }

        fn refusals_in(root: &Path) -> String {
            let fork_point = ForkPoint::resolve(&Git::new(root), "HEAD").expect("HEAD resolves");
            RatchetGate::new(root, fork_point)
                .checks(&[&LanguageRulesCensus])
                .expect("the gate measures")
                .iter()
                .map(|check| check.details())
                .collect()
        }

        fn words(count: usize) -> String {
            "word\n".repeat(count)
        }
    }

    #[test]
    fn the_limits_are_those_of_decision_rm_69bc() {
        assert_eq!(LanguageRulesCensus::FILE_WORDS.maximum, 3500);
        assert_eq!(LanguageRulesCensus::INDEX_WORDS.maximum, 1000);
        assert_eq!(LanguageRulesCensus::LINE_CHARACTERS.maximum, 400);
    }

    #[test]
    fn the_command_for_a_long_line_finds_a_line_over_the_limit() {
        let first_refused = LanguageRulesCensus::LINE_CHARACTERS.maximum + 1;
        let pattern = format!(".{{{first_refused}}}");
        assert!(
            LanguageRulesCensus::LINE_CHARACTERS
                .advice
                .contains(&pattern)
        );
    }

    #[test]
    fn files_at_each_limit_pass() {
        let rules = RulesRepository::forked_without_rules("rules-at-limits");
        let longest_line = format!("{}\n", "é".repeat(400));
        let file = RulesRepository::words(3499) + &longest_line;
        rules.repository.write(RulesRepository::FILE, &file);
        rules
            .repository
            .write("docs/language.md", &RulesRepository::words(1000));
        assert_eq!(rules.refusals(), "");
    }

    #[test]
    fn a_file_over_the_word_limit_is_refused() {
        let refusals = RulesRepository::refusals_of(
            "rules-file-words",
            RulesRepository::FILE,
            &RulesRepository::words(3501),
        );
        assert!(
            refusals.starts_with(
                "  docs/language/loans.md has 3501 words, over the limit of 3500, and did not exist at the base."
            ),
            "{refusals}"
        );
    }

    #[test]
    fn an_index_over_the_word_limit_is_refused() {
        let refusals = RulesRepository::refusals_of(
            "rules-index-words",
            "docs/language.md",
            &RulesRepository::words(1001),
        );
        assert!(
            refusals.starts_with("  docs/language.md has 1001 words, over the limit of 1000,"),
            "{refusals}"
        );
    }

    #[test]
    fn a_line_over_the_character_limit_is_refused_in_a_file_and_in_the_index() {
        for (name, file) in [
            ("rules-file-line", RulesRepository::FILE),
            ("rules-index-line", "docs/language.md"),
        ] {
            let refusals = RulesRepository::refusals_of(name, file, &"a".repeat(401));
            let expected = format!(
                "  {file} has 401 characters in its longest line outside code, over the limit of 400,"
            );
            assert!(refusals.starts_with(&expected), "{refusals}");
        }
    }

    #[test]
    fn a_file_that_is_not_markdown_is_left_alone() {
        let refusals = RulesRepository::refusals_of(
            "rules-other-file",
            "docs/language/words.txt",
            &RulesRepository::words(3501),
        );
        assert_eq!(refusals, "");
    }

    #[test]
    fn the_language_rules_of_this_repository_pass_every_limit() {
        let measurements = LanguageRulesCensus
            .measure(WorkspaceFixture::repository_root())
            .expect("the rules read");
        for measurement in measurements {
            assert!(!measurement.counts.is_empty());
            for (file, count) in measurement.counts {
                assert!(count <= measurement.limit.maximum, "{file}: {count}");
            }
        }
    }
}
