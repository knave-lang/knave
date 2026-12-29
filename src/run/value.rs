use std::cell::RefCell;
use std::rc::Rc;

use super::parted::Parted;
use super::place::Place;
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
    Reference(Place<Value>),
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

impl Value {
    pub const STRUCT_VARIANT: usize = 0;
    pub const SUCCESS_VARIANT: usize = 0;

    pub fn record(variant: usize, parts: Vec<Value>) -> Self {
        Self::Record(Rc::new(Record { variant, parts }))
    }

    pub fn into_cell(self) -> Cell {
        Rc::new(RefCell::new(self))
    }

    pub fn into_place(self) -> Place<Self> {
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
        self.part_ref(part).clone()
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
}

impl Parted for Value {
    fn part_ref(&self, part: usize) -> &Self {
        &self.as_record().parts[part]
    }

    fn part_mut(&mut self, part: usize) -> &mut Self {
        match self {
            Self::Record(record) => &mut Rc::make_mut(record).parts[part],
            _ => unreachable!("a checked program writes a part of a record only"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Value;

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
