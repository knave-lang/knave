use std::rc::Rc;

pub struct MapField {
    pub read: String,
    pub constructor: Rc<str>,
}

impl MapField {
    pub const BOUND_VALUE: &'static str = "old";
}
