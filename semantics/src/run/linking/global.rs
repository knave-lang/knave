use std::rc::Rc;

use crate::core::RustTemplate;

#[derive(Clone)]
pub enum Global {
    Function(usize),
    Constant(usize),
    Template(Rc<RustTemplate>),
}
