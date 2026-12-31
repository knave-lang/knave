use std::ops::{Deref, DerefMut};

pub struct Pattern;

impl Pattern {
    pub fn start() -> Self {
        Self
    }

    pub fn captures_size(&self) -> i64 {
        999
    }

    pub fn packed_weigh(self: Box<Self>) -> i64 {
        998
    }
}

pub trait Searched {
    fn joined_size(&self) -> i64 {
        997
    }

    fn founded_grow(&self) -> i64 {
        996
    }

    fn wrapped_open(self: Box<Self>) -> i64
    where
        Self: Sized,
    {
        995
    }
}

impl Searched for i64 {}

pub trait Marked {
    fn mark(&self) -> i64 {
        1
    }

    fn picked_max(&self) -> i64 {
        994
    }
}

impl<T> Marked for T {}

pub trait Held<'a> {
    fn captures_size(&self) -> i64 {
        992
    }
}

impl<'a> Held<'a> for i64 {}

pub struct Guard(i64);

impl Guard {
    pub fn new(held: i64) -> Self {
        Self(held)
    }

    pub fn guarded_grow(&self) -> i64 {
        993
    }
}

impl Deref for Guard {
    type Target = i64;

    fn deref(&self) -> &i64 {
        &self.0
    }
}

impl DerefMut for Guard {
    fn deref_mut(&mut self) -> &mut i64 {
        &mut self.0
    }
}
