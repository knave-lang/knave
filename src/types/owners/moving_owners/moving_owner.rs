use std::rc::Rc;

use crate::source::Span;
use crate::types::function_uses::UseKind;

pub struct MovingOwner {
    pub parameter: Rc<str>,
    pub function: Rc<str>,
    pub moving_struct: Rc<str>,
    pub open_parameters: Vec<Rc<str>>,
    pub passed_at: Span,
    pub passed_by: UseKind,
    pub callers: Vec<PassingCaller>,
}

pub struct PassingCaller {
    pub caller: Rc<str>,
    pub parameter: Option<Rc<str>>,
    pub callee: Rc<str>,
}
