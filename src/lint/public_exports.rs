use super::file_role::FileRole;
use super::project_files::ProjectFiles;
use crate::core::{BindingId, CoreModule};
use crate::expand::Program;

pub struct PublicExports;

impl PublicExports {
    pub fn of<'p>(
        program: &'p Program,
        files: &'p ProjectFiles,
    ) -> impl Iterator<Item = BindingId> + 'p {
        program
            .project_modules()
            .filter(|module| Self::is_library_root(module, files))
            .flat_map(|module| module.exports().bindings())
    }

    fn is_library_root(module: &CoreModule, files: &ProjectFiles) -> bool {
        files.role(module.source) == FileRole::LibraryRoot
    }
}

#[cfg(test)]
mod tests {
    use super::PublicExports;
    use crate::lint::expanded_source::ExpandedSource;
    use crate::lint::file_role::FileRole;
    use crate::lint::project_file::ProjectFile;
    use crate::lint::project_files::ProjectFiles;

    struct RootFixture;

    impl RootFixture {
        fn public_names(text: &str, role: FileRole) -> Vec<String> {
            let source = ExpandedSource::expand(text);
            let program = source.program();
            let entry = program.entry_module().source;
            let mut files = ProjectFiles::default();
            files.add(
                entry,
                ProjectFile {
                    first_loaded: entry,
                    role,
                },
            );
            PublicExports::of(program, &files)
                .map(|binding| program.bindings.get(binding).name().to_string())
                .collect()
        }
    }

    #[test]
    fn a_library_root_of_macros_alone_has_public_exports() {
        let text = "(export one)\n(defrule one (() 1))";
        assert_eq!(
            RootFixture::public_names(text, FileRole::LibraryRoot),
            ["one"]
        );
    }

    #[test]
    fn a_file_that_is_no_library_root_has_no_public_exports() {
        let text = "(export area)\n(defn area (width) width)";
        assert!(RootFixture::public_names(text, FileRole::Other).is_empty());
    }
}
