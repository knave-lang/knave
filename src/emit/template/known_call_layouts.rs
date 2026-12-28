use std::rc::Rc;

use super::call_layout::TemplateCallLayout;
use crate::core::{BindingId, RustTemplate};
use crate::emit::memo::Memo;

type InlineTexts = (Rc<str>, Option<Rc<str>>);

#[derive(Default)]
pub struct KnownCallLayouts {
    of_callees: Memo<BindingId, TemplateCallLayout>,
    of_inline_templates: Memo<InlineTexts, TemplateCallLayout>,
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
        template: &RustTemplate,
        layout_of: impl FnOnce() -> TemplateCallLayout,
    ) -> TemplateCallLayout {
        let lent = template.lent.as_ref();
        let texts = (
            Rc::clone(&template.template),
            lent.map(|lent| Rc::clone(&lent.template)),
        );
        (self.of_inline_templates).get_or_insert_with(&texts, layout_of)
    }
}
