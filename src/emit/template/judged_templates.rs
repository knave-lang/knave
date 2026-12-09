use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::Template;
use super::argument_layout::ArgumentLayout;
use crate::core::ParsedTemplate;
use crate::emit::format_arguments::FormatArguments;

#[derive(Default)]
pub struct JudgedTemplates {
    formatted: RefCell<FxHashMap<Rc<str>, Rc<[usize]>>>,
    layouts: RefCell<FxHashMap<Rc<str>, ArgumentLayout>>,
}

impl JudgedTemplates {
    pub fn template(&self, text: &Rc<str>) -> Template {
        let parsed = ParsedTemplate::parse(text).expect("the expansion stage checked the template");
        let formatted = Rc::clone(
            self.formatted
                .borrow_mut()
                .entry(Rc::clone(text))
                .or_insert_with(|| FormatArguments::new(parsed.pieces()).formatted().into()),
        );
        Template {
            parsed,
            formatted: OnceCell::from(formatted),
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
}
