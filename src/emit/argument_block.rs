use super::fragment::{Code, Fragment};
use super::preceded_code::PrecededCode;

#[derive(Default)]
pub struct ArgumentBlock {
    statements: Vec<Fragment>,
}

impl ArgumentBlock {
    pub fn temporary_base(position: usize) -> String {
        format!("call_argument_{position}")
    }

    pub fn bind(&mut self, temporary: &str, value: PrecededCode) {
        self.statements.push(Fragment::Newline);
        self.statements.extend(value.bind(temporary));
    }

    pub fn ending_with(mut self, call: Code) -> Code {
        self.statements.push(Fragment::Newline);
        self.statements.extend(call.fragments);
        Code::block(Fragment::braced(self.statements))
    }
}
