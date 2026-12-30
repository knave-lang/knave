use super::ty::{Bound, Type};

pub(super) trait LinkSources {
    fn variable_bounds(&self) -> impl Iterator<Item = (Type, &Bound)>;
    fn open_equalities(&self) -> impl Iterator<Item = [&Type; 2]>;
}
