use super::carried_type::CarriedType;

#[derive(Clone)]
pub struct FunctionFlow {
    pub result: CarriedType,
    pub parameters: Vec<CarriedType>,
}

pub trait PassedFunctions {
    fn flow_of(&self, position: usize, inputs: &[CarriedType]) -> Option<FunctionFlow>;
}

pub struct UnknownFunctions;

impl PassedFunctions for UnknownFunctions {
    fn flow_of(&self, _position: usize, _inputs: &[CarriedType]) -> Option<FunctionFlow> {
        None
    }
}
