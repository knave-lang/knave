use crate::diagnostic::Diagnostic;
use crate::interpret::Value;
use crate::language::Language;
use crate::reader::{Form, FormKind};
use crate::source::Span;

pub struct LanguageNames {
    call_site: Span,
}

impl LanguageNames {
    pub fn new(call_site: Span) -> Self {
        Self { call_site }
    }

    pub fn project_file_name(&self) -> Result<Value, Diagnostic> {
        self.text(&Language::project_file_name())
    }

    pub fn language_name(&self) -> Result<Value, Diagnostic> {
        self.text(Language::NAME)
    }

    fn text(&self, name: &str) -> Result<Value, Diagnostic> {
        let name = FormKind::String(name.into());
        Ok(Value::Form(Form::new(name, self.call_site)))
    }
}
