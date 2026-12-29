use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::argument_binding::ArgumentBinding;
use crate::core::{DeferredArguments, RustTemplate};

#[derive(Default)]
pub struct TemplateArguments {
    bindings: RefCell<FxHashMap<*const str, ArgumentBinding>>,
    deferred: RefCell<FxHashMap<*const str, DeferredArguments>>,
}

impl TemplateArguments {
    pub fn bound_by(&self, template: &RustTemplate) -> ArgumentBinding {
        Self::remembered(&self.bindings, template, ArgumentBinding::of)
    }

    pub fn deferred_by(&self, template: &RustTemplate) -> DeferredArguments {
        Self::remembered(&self.deferred, template, DeferredArguments::of)
    }

    fn remembered<T: Clone>(
        known: &RefCell<FxHashMap<*const str, T>>,
        template: &RustTemplate,
        read: impl FnOnce(&RustTemplate) -> T,
    ) -> T {
        let text = Rc::as_ptr(&template.template);
        if let Some(answer) = known.borrow().get(&text) {
            return answer.clone();
        }
        let answer = read(template);
        known.borrow_mut().insert(text, answer.clone());
        answer
    }
}
