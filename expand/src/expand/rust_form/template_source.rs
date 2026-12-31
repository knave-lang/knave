use crate::core::{ModuleId, ModulePath, TextAuthor, TextOrigin, TextSource};
use crate::expand::Expander;
use crate::modules::ModuleSources;
use crate::reader::{Form, Symbol};

pub(in crate::expand) struct TemplateSource<'e, 'x> {
    expander: &'e Expander<'x>,
}

impl<'e, 'x> TemplateSource<'e, 'x> {
    pub(in crate::expand) fn new(expander: &'e Expander<'x>) -> Self {
        Self { expander }
    }

    pub(in crate::expand) fn at_head(&self, head: &Form) -> TextSource {
        let introductions = self.expander.tables.scopes.introductions();
        match head.as_symbol() {
            Some(head) if introductions.carried_by(head) => self.of_macros_that_introduce(head),
            _ => self.in_module(),
        }
    }

    pub(in crate::expand) fn in_module(&self) -> TextSource {
        let module = self.expander.context.module;
        module.map_or(TextSource::PROGRAM, |module| self.of_module(module))
    }

    fn of_macros_that_introduce(&self, head: &Symbol) -> TextSource {
        let introductions = self.expander.tables.scopes.introductions();
        let macros = &self.expander.tables.macro_origins.introducing_macros;
        let is_embedded = |module| ModuleSources::is_embedded_prelude(self.path_of(module));
        TextSource {
            origin: macros.text_origin(introductions.on(head)),
            author: if macros.come_only_from(introductions.on(head), is_embedded) {
                TextAuthor::Compiler
            } else {
                TextAuthor::Program
            },
        }
    }

    fn of_module(&self, module: ModuleId) -> TextSource {
        let path = self.path_of(module);
        TextSource {
            origin: if ModuleSources::is_prelude(path) {
                TextOrigin::Embedded
            } else {
                TextOrigin::Written
            },
            author: if ModuleSources::is_embedded_prelude(path) {
                TextAuthor::Compiler
            } else {
                TextAuthor::Program
            },
        }
    }

    fn path_of(&self, module: ModuleId) -> &ModulePath {
        self.expander.modules.get(module).path()
    }
}
