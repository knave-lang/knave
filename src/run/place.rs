use std::cell::RefCell;
use std::rc::Rc;

use super::parted::Parted;

#[derive(Clone)]
pub struct Place<V> {
    cell: Rc<RefCell<V>>,
    path: Vec<usize>,
}

impl<V: Parted> Place<V> {
    pub fn of_cell(cell: Rc<RefCell<V>>) -> Self {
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

    pub fn read(&self) -> V {
        let root = self.cell.borrow();
        (self.path.iter())
            .fold(&*root, |value, part| value.part_ref(*part))
            .clone()
    }

    pub fn write(&self, value: V) {
        let mut root = self.cell.borrow_mut();
        *(self.path.iter()).fold(&mut *root, |value, part| value.part_mut(*part)) = value;
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::Place;
    use crate::core::PrimitiveType;
    use crate::run::value::Value;

    struct PlaceFixture;

    impl PlaceFixture {
        fn integer(value: i128) -> Value {
            Value::Integer(value, PrimitiveType::I64)
        }

        fn pair() -> Value {
            Value::record(
                Value::STRUCT_VARIANT,
                vec![Self::integer(1), Self::integer(2)],
            )
        }

        fn assert_is(value: &Value, expected: i128) {
            assert!(value.is_same_literal(&Self::integer(expected)));
        }
    }

    #[test]
    fn a_write_through_a_part_changes_the_cell_and_no_copy() {
        let cell = PlaceFixture::pair().into_cell();
        let copy = cell.borrow().clone();
        Place::of_cell(Rc::clone(&cell))
            .part(1)
            .write(PlaceFixture::integer(9));
        PlaceFixture::assert_is(&cell.borrow().part(1), 9);
        PlaceFixture::assert_is(&copy.part(1), 2);
    }

    #[test]
    fn a_write_to_a_place_that_holds_a_reference_replaces_the_reference() {
        let first = PlaceFixture::integer(1).into_cell();
        let second = PlaceFixture::integer(2).into_cell();
        let holder = Value::Reference(Place::of_cell(Rc::clone(&first))).into_cell();
        Place::of_cell(Rc::clone(&holder)).write(Value::Reference(Place::of_cell(second)));
        let held = holder.borrow().clone();
        PlaceFixture::assert_is(&held.into_place().read(), 2);
        PlaceFixture::assert_is(&first.borrow(), 1);
    }

    #[test]
    fn a_write_to_the_place_of_a_reference_changes_what_it_refers_to() {
        let owner = PlaceFixture::integer(1).into_cell();
        let reference = Value::Reference(Place::of_cell(Rc::clone(&owner)));
        reference.into_place().write(PlaceFixture::integer(5));
        PlaceFixture::assert_is(&owner.borrow(), 5);
    }
}
