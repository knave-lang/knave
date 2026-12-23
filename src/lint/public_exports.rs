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
        module
            .first_form()
            .is_some_and(|form| files.role(form.source()) == FileRole::LibraryRoot)
    }
}
