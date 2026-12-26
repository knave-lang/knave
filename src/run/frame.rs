use std::rc::Rc;

use super::value::{CapturedCell, Cell, Value};

pub struct Frame {
    slots: Vec<Slot>,
}

enum Slot {
    Own(Value),
    Shared(Cell),
}

impl Frame {
    pub fn new(slots: usize) -> Self {
        Self {
            slots: (0..slots).map(|_| Slot::Own(Value::Unit)).collect(),
        }
    }

    pub fn capturing(mut self, captured: &[CapturedCell]) -> Self {
        for capture in captured {
            self.slots[capture.slot] = Slot::Shared(Rc::clone(&capture.cell));
        }
        self
    }

    pub fn bind_parameters(&mut self, arguments: Vec<Value>) {
        for (slot, argument) in arguments.into_iter().enumerate() {
            self.bind(slot, argument);
        }
    }

    pub fn bind(&mut self, slot: usize, value: Value) {
        self.slots[slot] = Slot::Own(value);
    }

    pub fn value(&self, slot: usize) -> Value {
        match &self.slots[slot] {
            Slot::Own(value) => value.clone(),
            Slot::Shared(cell) => cell.borrow().clone(),
        }
    }

    pub fn cell(&mut self, slot: usize) -> Cell {
        let cell = match &mut self.slots[slot] {
            Slot::Own(value) => std::mem::replace(value, Value::Unit).into_cell(),
            Slot::Shared(cell) => Rc::clone(cell),
        };
        self.slots[slot] = Slot::Shared(Rc::clone(&cell));
        cell
    }
}

#[cfg(test)]
mod tests {
    use super::Frame;
    use crate::run::value::Value;

    #[test]
    fn a_slot_shares_its_cell_until_it_is_bound_again() {
        let mut frame = Frame::new(1);
        frame.bind_parameters(vec![Value::Bool(false)]);
        let cell = frame.cell(0);
        *cell.borrow_mut() = Value::Bool(true);
        assert!(matches!(frame.value(0), Value::Bool(true)));
        assert!(std::rc::Rc::ptr_eq(&cell, &frame.cell(0)));
        frame.bind(0, Value::Unit);
        assert!(matches!(&*cell.borrow(), Value::Bool(true)));
        assert!(matches!(frame.value(0), Value::Unit));
    }
}
