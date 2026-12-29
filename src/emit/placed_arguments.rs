use super::fragment::{Code, Fragment};
use super::preceded_code::PrecededCode;

#[derive(Default)]
pub struct PlacedArguments {
    statements: Vec<Fragment>,
    codes: Vec<Code>,
}

impl PlacedArguments {
    pub fn keep_in_the_call(&mut self, code: Code) {
        self.codes.push(code);
    }

    pub fn bind(&mut self, name: String, value: PrecededCode) {
        self.statements.push(Fragment::Newline);
        self.statements.extend(value.bind(&name));
        self.codes.push(Code::atom(name));
    }

    pub fn block(self, call: impl FnOnce(Vec<Code>) -> Code) -> Code {
        let mut statements = self.statements;
        statements.push(Fragment::Newline);
        statements.extend(call(self.codes).fragments);
        Code::block(Fragment::braced(statements))
    }
}
