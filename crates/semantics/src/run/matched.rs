use super::place::Place;
use super::value::Value;

pub enum Matched {
    Held(Value),
    Placed(Place<Value>),
}

impl Matched {
    pub fn value(&self) -> Value {
        match self {
            Self::Held(value) => value.clone(),
            Self::Placed(place) => place.read(),
        }
    }

    pub fn place(&self) -> Place<Value> {
        match self {
            Self::Held(_) => unreachable!("a pattern borrows a part of a borrowed value only"),
            Self::Placed(place) => place.clone(),
        }
    }

    pub fn part(&self, part: usize) -> Self {
        match self {
            Self::Held(value) => Self::Held(value.part(part)),
            Self::Placed(place) => Self::Placed(place.part(part)),
        }
    }
}
