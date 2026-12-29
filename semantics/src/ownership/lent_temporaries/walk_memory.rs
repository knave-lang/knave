use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::drop_point::DropPoint;
use super::memory::Memory;
use super::question::Question;
use crate::types::TypedExpr;

#[derive(Default)]
pub(super) struct WalkMemory {
    settled: Rc<RefCell<FxHashSet<Question>>>,
    settled_where_all_is_dropped: Rc<RefCell<FxHashSet<Question>>>,
    searched_calls: Rc<RefCell<FxHashSet<*const TypedExpr>>>,
}

impl WalkMemory {
    fn has_settled(&self, question: &Question) -> bool {
        self.settled.borrow().contains(question)
            || (self.settled_where_all_is_dropped.borrow()).contains(question)
    }
}

impl Memory for WalkMemory {
    fn of_another_walk(&self) -> Self {
        Self {
            searched_calls: Rc::clone(&self.searched_calls),
            ..Self::default()
        }
    }

    fn of_the_walk_at(&self, point: &DropPoint) -> Self {
        let settled_where_all_is_dropped = Rc::clone(&self.settled_where_all_is_dropped);
        let settled = if point.drops_all_that_it_encloses() {
            Rc::clone(&settled_where_all_is_dropped)
        } else {
            Rc::default()
        };
        Self {
            settled,
            settled_where_all_is_dropped,
            searched_calls: Rc::clone(&self.searched_calls),
        }
    }

    fn answer_once<T>(&self, question: Question, follow: impl FnOnce() -> Option<T>) -> Option<T> {
        if self.has_settled(&question) {
            return None;
        }
        let answer = follow();
        if answer.is_none() {
            self.settled.borrow_mut().insert(question);
        }
        answer
    }

    fn search_once<T>(&self, call: &TypedExpr, search: impl FnOnce() -> Option<T>) -> Option<T> {
        let is_first = (self.searched_calls.borrow_mut()).insert(std::ptr::from_ref(call));
        is_first.then(search).flatten()
    }
}
