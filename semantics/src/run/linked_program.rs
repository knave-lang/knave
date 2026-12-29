use super::function::Function;

pub struct LinkedProgram {
    pub entry: usize,
    pub functions: Vec<Function>,
    pub constants: Vec<Function>,
}
