use std::rc::Rc;

pub enum MacroHome {
    Prelude,
    Program(Rc<str>),
    Elsewhere,
}
