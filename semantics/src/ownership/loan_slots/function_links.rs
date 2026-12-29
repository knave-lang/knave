use std::rc::Rc;

use super::slot_links::SlotLinks;

pub struct FunctionLinks {
    parameters: Vec<Rc<SlotLinks>>,
}

#[derive(Default)]
pub struct PassedFunctions {
    by_position: Vec<Option<FunctionLinks>>,
}

#[derive(Clone, Copy)]
pub enum FlowSource {
    Argument(usize),
    ResultOfFunction(usize),
}

impl FunctionLinks {
    pub fn new(parameters: Vec<Rc<SlotLinks>>) -> Self {
        Self { parameters }
    }

    pub fn of_parameter(&self, position: usize) -> Rc<SlotLinks> {
        let known = self.parameters.get(position).cloned();
        known.unwrap_or_else(|| Rc::new(SlotLinks::everywhere()))
    }
}

impl PassedFunctions {
    pub fn follow_a_function(&self) -> bool {
        self.by_position.iter().any(Option::is_some)
    }

    pub fn new(by_position: Vec<Option<FunctionLinks>>) -> Self {
        Self { by_position }
    }

    pub fn at(&self, position: usize) -> Option<&FunctionLinks> {
        self.by_position.get(position)?.as_ref()
    }
}
