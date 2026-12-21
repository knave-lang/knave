use std::marker::PhantomData;

use super::Request;

pub struct Source<T>(PhantomData<fn() -> T>);

impl<T> Source<T> {
    pub fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T: 'static> Request for Source<T> {
    type Answer<'a> = &'a mut T;
}
