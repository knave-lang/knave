use crate::core::{ModuleId, TextOrigin};
use crate::expand::Expander;
use crate::modules::ModuleSources;
use crate::reader::Form;

pub(in crate::expand) struct TemplateOrigin<'e, 'x> {
    expander: &'e Expander<'x>,
}

impl<'e, 'x> TemplateOrigin<'e, 'x> {
    pub(in crate::expand) fn new(expander: &'e Expander<'x>) -> Self {
        Self { expander }
    }

    pub(in crate::expand) fn at_head(&self, head: &Form) -> TextOrigin {
        let introductions = self.expander.tables.scopes.introductions();
        match head.as_symbol() {
            Some(head) if introductions.carried_by(head) => {
                let macros = &self.expander.tables.macro_origins.introducing_macros;
                let is_embedded = |module| self.origin_of(module) == TextOrigin::Embedded;
                if macros.come_only_from(introductions.on(head), is_embedded) {
                    TextOrigin::Embedded
                } else {
                    TextOrigin::Written
                }
            }
            _ => self.in_module(),
        }
    }

    pub(in crate::expand) fn in_module(&self) -> TextOrigin {
        let module = self.expander.context.module;
        module.map_or(TextOrigin::Written, |module| self.origin_of(module))
    }

    fn origin_of(&self, module: ModuleId) -> TextOrigin {
        let path = self.expander.modules.get(module).path();
        if ModuleSources::is_embedded_prelude(path) {
            TextOrigin::Embedded
        } else {
            TextOrigin::Written
        }
    }
}
