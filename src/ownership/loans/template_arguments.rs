use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::argument_binding::ArgumentBinding;
use crate::core::{DeferredArguments, RustTemplate};

#[derive(Default)]
pub struct TemplateArguments {
    bindings: RefCell<FxHashMap<Rc<str>, ArgumentBinding>>,
    deferred: RefCell<FxHashMap<Rc<str>, DeferredArguments>>,
}

impl TemplateArguments {
    pub fn bound_by(&self, template: &RustTemplate) -> ArgumentBinding {
        Self::remembered(&self.bindings, template, ArgumentBinding::of)
    }

    pub fn deferred_by(&self, template: &RustTemplate) -> DeferredArguments {
        Self::remembered(&self.deferred, template, DeferredArguments::of)
    }

    fn remembered<T: Clone>(
        known: &RefCell<FxHashMap<Rc<str>, T>>,
        template: &RustTemplate,
        read: impl FnOnce(&RustTemplate) -> T,
    ) -> T {
        if let Some(answer) = known.borrow().get(&template.template) {
            return answer.clone();
        }
        let answer = read(template);
        (known.borrow_mut()).insert(template.template.clone(), answer.clone());
        answer
    }
}
