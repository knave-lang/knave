use std::cell::{Cell, RefCell};

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct ListBuffer<Item> {
    items: RefCell<Vec<Item>>,
    held_by_a_list: Cell<bool>,
}

impl<Item: Clone> ListBuffer<Item> {
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items: RefCell::new(items),
            held_by_a_list: Cell::new(false),
        }
    }

    pub fn len(&self) -> usize {
        self.items.borrow().len()
    }

    pub fn item(&self, index: usize) -> Item {
        self.items.borrow()[index].clone()
    }

    pub fn extend(&self, extra: Vec<Item>) {
        self.items.borrow_mut().extend(extra);
    }

    pub fn grows_without_a_cycle_at(&self, end: usize) -> bool {
        !self.held_by_a_list.get() && self.len() == end
    }

    pub fn hold(&self) {
        self.held_by_a_list.set(true);
    }
}
