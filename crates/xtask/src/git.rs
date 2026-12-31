use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Output};

use crate::failure::TaskFailure;

#[derive(Clone, Copy)]
pub struct Git<'a> {
    workspace: &'a Path,
}

impl<'a> Git<'a> {
    pub const PROGRAM: &'static str = "git";
    const LOCALE_VARIABLE: &'static str = "LC_ALL";
    const UNTRANSLATED_LOCALE: &'static str = "C";
    const INDEX_VARIABLE: &'static str = "GIT_INDEX_FILE";
    const WORK_TREE_VARIABLE: &'static str = "GIT_WORK_TREE";
    const LIST_FILES_NOT_IGNORED: [&'static str; 5] = [
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
    ];

    pub fn new(workspace: &'a Path) -> Self {
        Self { workspace }
    }

    pub fn run(&self, arguments: &[&str]) -> Result<Output, TaskFailure> {
        self.command(arguments)
            .output()
            .map_err(|error| TaskFailure::tool_missing(Self::PROGRAM, error))
    }

    pub fn succeed(&self, arguments: &[&str]) -> Result<Vec<u8>, TaskFailure> {
        Self::standard_output(self.run(arguments)?, arguments)
    }

    pub fn succeed_with_index(
        &self,
        index: &Path,
        arguments: &[&str],
    ) -> Result<Vec<u8>, TaskFailure> {
        self.succeed_with_variable((Self::INDEX_VARIABLE, index), arguments)
    }

    pub fn merge_base(&self, revision: &str) -> Result<String, TaskFailure> {
        let output = self.run(&["merge-base", revision, "HEAD"])?;
        if !output.status.success() {
            return Err(TaskFailure::unknown_revision(revision));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn trailers_since(&self, key: &str, base: &str) -> Result<String, TaskFailure> {
        let format = format!("--format=%(trailers:key={key},valueonly)");
        let log = self.succeed(&["log", &format, &format!("{base}..HEAD")])?;
        Ok(String::from_utf8_lossy(&log).into_owned())
    }

    pub fn files_not_ignored(&self) -> Result<BTreeSet<String>, TaskFailure> {
        let work_tree = (Self::WORK_TREE_VARIABLE, self.workspace);
        let listing = self.succeed_with_variable(work_tree, &Self::LIST_FILES_NOT_IGNORED)?;
        Ok(String::from_utf8_lossy(&listing)
            .split_terminator('\0')
            .filter(|file| self.workspace.join(file).is_file())
            .map(String::from)
            .collect())
    }

    fn succeed_with_variable(
        &self,
        (variable, path): (&str, &Path),
        arguments: &[&str],
    ) -> Result<Vec<u8>, TaskFailure> {
        let output = self
            .command(arguments)
            .env(variable, path)
            .output()
            .map_err(|error| TaskFailure::tool_missing(Self::PROGRAM, error))?;
        Self::standard_output(output, arguments)
    }

    fn standard_output(output: Output, arguments: &[&str]) -> Result<Vec<u8>, TaskFailure> {
        if output.status.success() {
            Ok(output.stdout)
        } else {
            let subcommand = arguments.first().copied().unwrap_or_default();
            let tool = format!("{} {subcommand}", Self::PROGRAM);
            Err(TaskFailure::tool_failed(&tool, &output.stderr))
        }
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(Self::PROGRAM);
        command
            .args(arguments)
            .env(Self::LOCALE_VARIABLE, Self::UNTRANSLATED_LOCALE)
            .current_dir(self.workspace);
        command
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::*;
    use crate::revision_tree::RevisionTree;
    use crate::temporary_repository::TemporaryRepository;

    struct ListedFiles;

    impl ListedFiles {
        fn under(root: &Path) -> Vec<String> {
            let files = Git::new(root)
                .files_not_ignored()
                .expect("git lists the files");
            files.into_iter().collect()
        }
    }

    #[test]
    fn pins_the_untranslated_locale() {
        let command = Git::new(Path::new("/checkout")).command(&["status"]);
        let locale = command
            .get_envs()
            .find(|(variable, _)| *variable == OsStr::new(Git::LOCALE_VARIABLE))
            .and_then(|(_, value)| value);
        assert_eq!(locale, Some(OsStr::new(Git::UNTRANSLATED_LOCALE)));
    }

    #[test]
    fn a_failed_command_names_its_subcommand() {
        let failure = Git::new(Path::new(env!("CARGO_MANIFEST_DIR")))
            .succeed(&["rev-parse", "--verify", "no-such-revision"])
            .expect_err("the revision is unknown");
        assert!(failure.to_string().contains("git rev-parse"), "{failure}");
    }

    #[test]
    fn the_listed_files_leave_out_the_ignored_and_the_deleted() {
        let repository = TemporaryRepository::initialized("git-files");
        repository.write(".gitignore", "/target\n");
        repository.write("src/deleted.rs", "");
        repository.write("src/tracked.rs", "");
        repository.commit_all();
        repository.remove("src/deleted.rs");
        repository.write("src/untracked.rs", "");
        repository.write("target/ignored.rs", "");
        assert_eq!(
            ListedFiles::under(repository.root()),
            [".gitignore", "src/tracked.rs", "src/untracked.rs"]
        );
    }

    #[test]
    fn a_revision_tree_in_an_ignored_folder_lists_its_own_files() {
        let repository = TemporaryRepository::initialized("git-files-revision");
        repository.write(".gitignore", "/target\n");
        repository.write("src/old.rs", "");
        repository.commit_all();
        repository.remove("src/old.rs");
        repository.write("src/new.rs", "");
        repository.git(&["add", "."]);
        let tree = RevisionTree::extract(repository.root(), "HEAD").expect("it extracts");
        assert_eq!(
            ListedFiles::under(tree.root()),
            [".gitignore", "src/old.rs"]
        );
    }
}
