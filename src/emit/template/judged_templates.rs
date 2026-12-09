use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::Template;
use super::argument_layout::ArgumentLayout;
use super::call_layout::TemplateCallLayout;
use crate::core::{BindingId, ParsedTemplate};
use crate::emit::format_arguments::FormatArguments;

#[derive(Default)]
pub struct JudgedTemplates {
    judged: RefCell<FxHashMap<Rc<str>, Rc<JudgedTemplate>>>,
    layouts: RefCell<FxHashMap<Rc<str>, ArgumentLayout>>,
    call_layouts: RefCell<FxHashMap<BindingId, TemplateCallLayout>>,
}

impl JudgedTemplates {
    pub fn template(&self, text: &Rc<str>) -> Template {
        let judged = self.judged(text);
        Template {
            parsed: judged.parsed.clone(),
            formatted: OnceCell::from(Rc::clone(&judged.formatted)),
        }
    }

    pub fn argument_layout(&self, text: &Rc<str>) -> ArgumentLayout {
        if let Some(known) = self.layouts.borrow().get(text) {
            return known.clone();
        }
        let layout = ArgumentLayout::of(&self.template(text));
        self.layouts
            .borrow_mut()
            .insert(Rc::clone(text), layout.clone());
        layout
    }

    pub fn call_layout(
        &self,
        callee: BindingId,
        layout_of: impl FnOnce() -> TemplateCallLayout,
    ) -> TemplateCallLayout {
        if let Some(known) = self.call_layouts.borrow().get(&callee) {
            return known.clone();
        }
        let layout = layout_of();
        self.call_layouts
            .borrow_mut()
            .insert(callee, layout.clone());
        layout
    }

    fn judged(&self, text: &Rc<str>) -> Rc<JudgedTemplate> {
        if let Some(known) = self.judged.borrow().get(text) {
            return Rc::clone(known);
        }
        let judged = Rc::new(JudgedTemplate::of(text));
        self.judged
            .borrow_mut()
            .insert(Rc::clone(text), Rc::clone(&judged));
        judged
    }
}

struct JudgedTemplate {
    parsed: ParsedTemplate,
    formatted: Rc<[usize]>,
}

impl JudgedTemplate {
    fn of(text: &str) -> Self {
        let parsed = ParsedTemplate::parse(text).expect("the expansion stage checked the template");
        let formatted = FormatArguments::new(parsed.pieces()).formatted().into();
        Self { parsed, formatted }
    }
}
