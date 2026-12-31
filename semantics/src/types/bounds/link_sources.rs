use crate::types::ty::{Bound, Type};

pub(in crate::types) trait LinkSources {
    fn variable_bounds(&self) -> impl Iterator<Item = (Type, &Bound)>;
    fn open_equalities(&self) -> impl Iterator<Item = [&Type; 2]>;
}
