use std::path::Path;

use crate::modules::ProjectTree;

pub struct NestedProjects<'r> {
    root: &'r Path,
}

impl<'r> NestedProjects<'r> {
    pub fn under(root: &'r Path) -> Self {
        Self { root }
    }

    pub fn hold(&self, file: &Path) -> bool {
        file.ancestors()
            .skip(1)
            .take_while(|folder| *folder != self.root)
            .any(ProjectTree::holds_a_project)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::NestedProjects;
    use crate::cli::temporary_directory::TemporaryDirectory;
    use crate::language::Language;

    struct NestedFixture {
        directory: TemporaryDirectory,
    }

    impl NestedFixture {
        fn new() -> Self {
            let directory = TemporaryDirectory::create().expect("a scratch directory is created");
            let nested = directory.path().join("tests/app");
            fs::create_dir_all(&nested).expect("the scratch directory is writable");
            for folder in [directory.path(), nested.as_path()] {
                fs::write(folder.join(Language::project_file_name()), "")
                    .expect("the scratch directory is writable");
            }
            Self { directory }
        }

        fn is_nested(&self, file: &str) -> bool {
            NestedProjects::under(self.directory.path()).hold(&self.directory.path().join(file))
        }
    }

    #[test]
    fn a_file_at_any_depth_of_a_nested_project_is_held() {
        let fixture = NestedFixture::new();
        assert!(fixture.is_nested("tests/app/part.knv"));
        assert!(fixture.is_nested("tests/app/src/part.knv"));
    }

    #[test]
    fn a_file_of_the_outer_project_is_not_held() {
        let fixture = NestedFixture::new();
        assert!(!fixture.is_nested("part.knv"));
        assert!(!fixture.is_nested("tests/part.knv"));
    }
}
