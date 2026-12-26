use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::exit_status::ExitStatus;
use super::tree_file::TreeFile;
use super::tree_modules::TreeModules;
use crate::modules::ProjectTree;

pub struct WalkedFiles {
    root: PathBuf,
    trees: Vec<Rc<TreeModules>>,
    sources: Vec<PathBuf>,
    failure: Option<ExitStatus>,
}

impl WalkedFiles {
    pub fn under(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            trees: Vec::new(),
            sources: Vec::new(),
            failure: None,
        }
    }

    pub fn add_tree(&mut self, walked: Result<Rc<TreeModules>, ExitStatus>) {
        match walked {
            Ok(tree) => self.trees.push(tree),
            Err(status) => self.record_failure(status),
        }
    }

    pub fn add_sources(&mut self, sources: Vec<PathBuf>) {
        self.sources.extend(sources);
    }

    pub fn record_failure(&mut self, status: ExitStatus) {
        self.failure.get_or_insert(status);
    }

    pub fn paths(&self) -> Result<Vec<&Path>, ExitStatus> {
        match self.failure {
            Some(status) => Err(status),
            None => {
                let sources = self.sources.iter().map(PathBuf::as_path);
                Ok(sources.chain(self.tree_paths()).collect())
            }
        }
    }

    fn tree_paths(&self) -> impl Iterator<Item = &Path> {
        self.trees
            .iter()
            .flat_map(|tree| &tree.files)
            .map(TreeFile::path)
            .filter(|path| !ProjectTree::lies_in_nested_project(path, &self.root))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use super::WalkedFiles;
    use crate::cli::exit_status::ExitStatus;
    use crate::cli::temporary_directory::TemporaryDirectory;
    use crate::cli::tree_file::TreeFile;
    use crate::cli::tree_modules::TreeModules;
    use crate::language::Language;

    struct TreeFixture;

    impl TreeFixture {
        fn holding(file: PathBuf) -> Rc<TreeModules> {
            Rc::new(TreeModules {
                files: vec![TreeFile::new("part".to_string(), file)],
                hidden_folders: Vec::new(),
                project_files: Vec::new(),
            })
        }
    }

    #[test]
    fn the_files_of_every_walk_are_kept() {
        let mut walked = WalkedFiles::under(Path::new(""));
        walked.add_tree(Ok(TreeFixture::holding(PathBuf::from("tests/main.knv"))));
        walked.add_tree(Ok(TreeFixture::holding(PathBuf::from("tasks/main.knv"))));
        walked.add_sources(vec![PathBuf::from("src/main.knv")]);
        assert_eq!(
            walked.paths(),
            Ok(["src/main.knv", "tests/main.knv", "tasks/main.knv"]
                .map(Path::new)
                .to_vec())
        );
    }

    #[test]
    fn a_failed_walk_leaves_no_files() {
        let mut walked = WalkedFiles::under(Path::new(""));
        walked.add_sources(vec![PathBuf::from("src/main.knv")]);
        walked.add_tree(Err(ExitStatus::UsageError));
        walked.add_tree(Ok(TreeFixture::holding(PathBuf::from("tests/main.knv"))));
        assert_eq!(walked.paths(), Err(ExitStatus::UsageError));
    }

    #[test]
    fn a_file_of_a_project_nested_in_a_tree_is_left_out() {
        let directory = TemporaryDirectory::create().expect("a scratch directory is created");
        let nested = directory.path().join("tests/app");
        fs::create_dir_all(&nested).expect("the scratch directory is writable");
        fs::write(nested.join(Language::project_file_name()), "")
            .expect("the scratch directory is writable");
        let mut walked = WalkedFiles::under(directory.path());
        walked.add_tree(Ok(TreeFixture::holding(nested.join("part.knv"))));
        assert_eq!(walked.paths(), Ok(Vec::new()));
    }
}
