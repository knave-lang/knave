use std::cell::RefCell;
use std::rc::Rc;

use crate::core::PrimitiveType;

pub type Cell = Rc<RefCell<Value>>;

#[derive(Clone)]
pub enum Value {
    Unit,
    Bool(bool),
    Integer(i128, PrimitiveType),
    Single(f32),
    Double(f64),
    Text(Rc<str>),
    Record(Rc<Record>),
    Closure(Rc<Closure>),
    Reference(Place),
}

#[derive(Clone)]
pub struct Record {
    pub variant: usize,
    pub parts: Vec<Value>,
}

pub struct Closure {
    pub function: usize,
    pub captured: Vec<CapturedCell>,
}

#[derive(Clone)]
pub struct CapturedCell {
    pub slot: usize,
    pub cell: Cell,
}

#[derive(Clone)]
pub struct Place {
    cell: Cell,
    path: Vec<usize>,
}

impl Value {
    pub const FIRST_VARIANT: usize = 0;

    pub fn record(variant: usize, parts: Vec<Value>) -> Self {
        Self::Record(Rc::new(Record { variant, parts }))
    }

    pub fn into_cell(self) -> Cell {
        Rc::new(RefCell::new(self))
    }

    pub fn into_place(self) -> Place {
        match self {
            Self::Reference(place) => place,
            _ => unreachable!("linking follows a value only where its type is a `mut` type"),
        }
    }

    pub fn as_record(&self) -> &Record {
        match self {
            Self::Record(record) => record,
            _ => unreachable!("a checked program reads a part of a record only"),
        }
    }

    pub fn part(&self, part: usize) -> Self {
        self.as_record().parts[part].clone()
    }

    pub fn is_same_literal(&self, literal: &Value) -> bool {
        match (self, literal) {
            (Self::Bool(value), Self::Bool(literal)) => value == literal,
            (Self::Integer(value, _), Self::Integer(literal, _)) => value == literal,
            (Self::Single(value), Self::Single(literal)) => value == literal,
            (Self::Double(value), Self::Double(literal)) => value == literal,
            (Self::Text(value), Self::Text(literal)) => value == literal,
            _ => false,
        }
    }

    fn part_mut(&mut self, part: usize) -> &mut Self {
        match self {
            Self::Record(record) => &mut Rc::make_mut(record).parts[part],
            _ => unreachable!("a checked program writes a part of a record only"),
        }
    }
}

impl Place {
    pub fn of_cell(cell: Cell) -> Self {
        Self {
            cell,
            path: Vec::new(),
        }
    }

    pub fn part(&self, part: usize) -> Self {
        let mut path = self.path.clone();
        path.push(part);
        Self {
            cell: Rc::clone(&self.cell),
            path,
        }
    }

    pub fn read(&self) -> Value {
        let root = self.cell.borrow();
        (self.path.iter())
            .fold(&*root, |value, part| &value.as_record().parts[*part])
            .clone()
    }

    pub fn write(&self, value: Value) {
        let mut root = self.cell.borrow_mut();
        *(self.path.iter()).fold(&mut *root, |value, part| value.part_mut(*part)) = value;
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::{Place, Value};
    use crate::core::PrimitiveType;

    struct ValueFixture;

    impl ValueFixture {
        fn integer(value: i128) -> Value {
            Value::Integer(value, PrimitiveType::I64)
        }

        fn pair() -> Value {
            Value::record(
                Value::FIRST_VARIANT,
                vec![Self::integer(1), Self::integer(2)],
            )
        }

        fn assert_is(value: &Value, expected: i128) {
            assert!(value.is_same_literal(&Self::integer(expected)));
        }
    }

    #[test]
    fn a_write_through_a_part_changes_the_cell_and_no_copy() {
        let cell = ValueFixture::pair().into_cell();
        let copy = cell.borrow().clone();
        Place::of_cell(Rc::clone(&cell))
            .part(1)
            .write(ValueFixture::integer(9));
        ValueFixture::assert_is(&cell.borrow().part(1), 9);
        ValueFixture::assert_is(&copy.part(1), 2);
    }

    #[test]
    fn a_write_to_a_place_that_holds_a_reference_replaces_the_reference() {
        let first = ValueFixture::integer(1).into_cell();
        let second = ValueFixture::integer(2).into_cell();
        let holder = Value::Reference(Place::of_cell(Rc::clone(&first))).into_cell();
        Place::of_cell(Rc::clone(&holder)).write(Value::Reference(Place::of_cell(second)));
        let held = holder.borrow().clone();
        ValueFixture::assert_is(&held.into_place().read(), 2);
        ValueFixture::assert_is(&first.borrow(), 1);
    }

    #[test]
    fn a_write_to_the_place_of_a_reference_changes_what_it_refers_to() {
        let owner = ValueFixture::integer(1).into_cell();
        let reference = Value::Reference(Place::of_cell(Rc::clone(&owner)));
        reference.into_place().write(ValueFixture::integer(5));
        ValueFixture::assert_is(&owner.borrow(), 5);
    }

    #[test]
    fn literals_are_the_same_only_with_one_kind_and_one_value() {
        let same = [
            (Value::Bool(true), Value::Bool(true)),
            (Value::Single(1.5), Value::Single(1.5)),
            (Value::Double(1.5), Value::Double(1.5)),
            (Value::Text("a".into()), Value::Text("a".into())),
        ];
        assert!(same.iter().all(|(left, right)| left.is_same_literal(right)));
        let apart = [
            (Value::Bool(true), Value::Bool(false)),
            (Value::Single(1.5), Value::Single(2.5)),
            (Value::Double(1.5), Value::Double(2.5)),
            (Value::Text("a".into()), Value::Text("b".into())),
            (Value::Unit, Value::Bool(true)),
        ];
        assert!(!(apart.iter()).any(|(left, right)| left.is_same_literal(right)));
    }
}
