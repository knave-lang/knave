use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::question::Question;
use super::reached_value::ReachedValue;
use crate::types::TypedExpr;

#[derive(Default)]
pub(super) struct WalkMemory {
    settled: RefCell<FxHashSet<Question>>,
    searched_calls: Rc<RefCell<FxHashSet<*const TypedExpr>>>,
}

impl WalkMemory {
    pub(super) fn within_a_call(&self) -> Self {
        Self {
            settled: RefCell::default(),
            searched_calls: Rc::clone(&self.searched_calls),
        }
    }

    pub(super) fn has_settled(&self, question: &Question) -> bool {
        self.settled.borrow().contains(question)
    }

    pub(super) fn settle(&self, question: Question) {
        self.settled.borrow_mut().insert(question);
    }

    pub(super) fn first_search_of<'e>(
        &self,
        call: &'e TypedExpr,
        search: impl FnOnce() -> Option<ReachedValue<'e>>,
    ) -> Option<ReachedValue<'e>> {
        let is_first = (self.searched_calls.borrow_mut()).insert(std::ptr::from_ref(call));
        is_first.then(search).flatten()
    }
}
