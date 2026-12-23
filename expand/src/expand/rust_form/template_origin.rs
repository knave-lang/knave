use crate::core::TextOrigin;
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
                macros.text_origin(introductions.on(head))
            }
            _ => self.in_module(),
        }
    }

    pub(in crate::expand) fn in_module(&self) -> TextOrigin {
        let module = self.expander.current_module;
        match module.map(|module| self.expander.modules.get(module)) {
            Some(module) if ModuleSources::is_prelude(module.path()) => TextOrigin::Embedded,
            _ => TextOrigin::Written,
        }
    }
}
