use std::rc::Rc;

use crate::interpret::SourceQueries;
use crate::modules::ProjectFolder;
use crate::reader::Form;
use crate::source::Span;

#[derive(Default)]
pub struct KnownSources {
    pub introducing: Option<Rc<str>>,
    pub are_folders: bool,
}

impl SourceQueries for KnownSources {
    fn form_location(&self, _form: &Form) -> String {
        String::new()
    }

    fn is_folder(&self, _form: &Form) -> bool {
        self.are_folders
    }

    fn project_folders(&self, _form: &Form) -> Vec<ProjectFolder> {
        Vec::new()
    }

    fn introducing_macro(&self, _form: &Form) -> Option<Rc<str>> {
        self.introducing.clone()
    }

    fn read_literal_form(
        &self,
        _literal: Span,
        _value: &str,
        _character: usize,
    ) -> Option<(Form, usize)> {
        None
    }
}
