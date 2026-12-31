use crate::core::{ModuleId, TextAuthor};
use crate::expand::Expander;
use crate::modules::ModuleSources;
use crate::reader::Form;

pub(in crate::expand) struct TemplateAuthor<'e, 'x> {
    expander: &'e Expander<'x>,
}

impl<'e, 'x> TemplateAuthor<'e, 'x> {
    pub(in crate::expand) fn new(expander: &'e Expander<'x>) -> Self {
        Self { expander }
    }

    pub(in crate::expand) fn at_head(&self, head: &Form) -> TextAuthor {
        let introductions = self.expander.tables.scopes.introductions();
        match head.as_symbol() {
            Some(head) if introductions.carried_by(head) => {
                let macros = &self.expander.tables.macro_origins.introducing_macros;
                let is_embedded = |module| self.author_of(module) == TextAuthor::Compiler;
                if macros.come_only_from(introductions.on(head), is_embedded) {
                    TextAuthor::Compiler
                } else {
                    TextAuthor::Program
                }
            }
            _ => self.in_module(),
        }
    }

    pub(in crate::expand) fn in_module(&self) -> TextAuthor {
        let module = self.expander.context.module;
        module.map_or(TextAuthor::Program, |module| self.author_of(module))
    }

    fn author_of(&self, module: ModuleId) -> TextAuthor {
        let path = self.expander.modules.get(module).path();
        if ModuleSources::is_embedded_prelude(path) {
            TextAuthor::Compiler
        } else {
            TextAuthor::Program
        }
    }
}
