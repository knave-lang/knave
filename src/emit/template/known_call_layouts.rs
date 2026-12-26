use std::rc::Rc;

use super::call_layout::{CalledText, TemplateCallLayout};
use crate::core::BindingId;
use crate::emit::memo::Memo;

#[derive(Default)]
pub struct KnownCallLayouts {
    of_callees: Memo<BindingId, TemplateCallLayout>,
    of_inline_templates: Memo<Rc<str>, TemplateCallLayout>,
    called_texts: Memo<Rc<str>, Rc<CalledText>>,
}

impl KnownCallLayouts {
    pub fn of_callee(
        &self,
        callee: BindingId,
        layout_of: impl FnOnce() -> TemplateCallLayout,
    ) -> TemplateCallLayout {
        self.of_callees.get_or_insert_with(&callee, layout_of)
    }

    pub fn of_inline_template(
        &self,
        text: &Rc<str>,
        layout_of: impl FnOnce() -> TemplateCallLayout,
    ) -> TemplateCallLayout {
        self.of_inline_templates.get_or_insert_with(text, layout_of)
    }

    pub fn called_text(
        &self,
        text: &Rc<str>,
        read: impl FnOnce() -> Rc<CalledText>,
    ) -> Rc<CalledText> {
        self.called_texts.get_or_insert_with(text, read)
    }
}
