use std::rc::Rc;

use super::moved_place::MovedPlace;

#[derive(Clone)]
pub struct TakenWhole {
    pub place: MovedPlace,
    pub type_name: Rc<str>,
}
